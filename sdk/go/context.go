// Package runinator provides typed actions and invocation-scoped services.
package runinator

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

const ProtocolVersion = 1
const MaxResponseBytes = 8 * 1024 * 1024

type InvocationRequest struct {
	TimeoutSeconds    float64 `json:"timeout_secs"`
	ArtifactDirectory string  `json:"artifact_dir"`
	EventsPath        string  `json:"events_jsonl_path"`
	Workspace         *string `json:"workspace_path,omitempty"`
	IdempotencyKey    *string `json:"idempotency_key,omitempty"`
}
type Context struct {
	Request InvocationRequest
	started time.Time
	emit    func(any) error
	mutex   sync.Mutex
}

func NewContext(request InvocationRequest) *Context {
	return NewContextWithEmitter(request, func(frame any) error { return json.NewEncoder(os.Stdout).Encode(frame) })
}
func NewContextWithEmitter(request InvocationRequest, emit func(any) error) *Context {
	return &Context{Request: request, started: time.Now(), emit: emit}
}
func (c *Context) DeadlineSeconds() (float64, error) {
	remaining := c.Request.TimeoutSeconds - time.Since(c.started).Seconds()
	if remaining <= 0 {
		return 0, &ProviderError{"FUNC005", "packages.invocation_timeout", "invocation deadline expired"}
	}
	return remaining, nil
}
func (c *Context) Checkpoint() error {
	if c.Request.EventsPath != "" {
		_, err := os.Stat(filepath.Join(filepath.Dir(c.Request.EventsPath), "cancel.signal"))
		if err == nil {
			return &ProviderError{"FUNC006", "packages.invocation_canceled", "invocation canceled"}
		}
		if !os.IsNotExist(err) {
			return err
		}
	}
	_, err := c.DeadlineSeconds()
	return err
}
func (c *Context) OperationKey(explicit string) (string, error) {
	key := explicit
	if key == "" && c.Request.IdempotencyKey != nil {
		key = *c.Request.IdempotencyKey
	}
	if strings.TrimSpace(key) == "" {
		return "", invalid("an idempotency key is required")
	}
	return key, nil
}
func (c *Context) send(frame any) error {
	c.mutex.Lock()
	defer c.mutex.Unlock()
	return c.emit(frame)
}
func (c *Context) Emit(event any) error {
	if err := c.Checkpoint(); err != nil {
		return err
	}
	return c.send(map[string]any{"protocol": 1, "kind": "event", "event": event})
}
func (c *Context) Message(message string) error {
	return c.Emit(map[string]any{"type": "message", "message": message})
}
func (c *Context) Progress(kind string, payload any) error {
	return c.Emit(map[string]any{"type": "progress", "kind": kind, "payload": payload})
}

type ArtifactOptions struct {
	MimeType string
	Metadata map[string]any
}

func (c *Context) Artifact(name string, content []byte, options ArtifactOptions) (string, error) {
	if name == "" || name == "." || name == ".." || strings.ContainsAny(name, "/\\\x00") {
		return "", invalid("artifact name must be a filename")
	}
	if err := c.Checkpoint(); err != nil {
		return "", err
	}
	if err := os.MkdirAll(c.Request.ArtifactDirectory, 0700); err != nil {
		return "", err
	}
	target := filepath.Join(c.Request.ArtifactDirectory, name)
	file, err := os.OpenFile(target, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
	if err != nil {
		return "", err
	}
	_, err = file.Write(content)
	closeErr := file.Close()
	if err != nil {
		return "", err
	}
	if closeErr != nil {
		return "", closeErr
	}
	mime := options.MimeType
	if mime == "" {
		mime = "application/octet-stream"
	}
	metadata := options.Metadata
	if metadata == nil {
		metadata = map[string]any{}
	}
	err = c.Emit(map[string]any{"type": "artifact", "name": name, "uri": target, "size_bytes": len(content), "mime_type": mime, "metadata": metadata})
	return target, err
}

type ProcessRequest struct {
	Argv              []string          `json:"argv"`
	Cwd               *string           `json:"cwd"`
	Environment       map[string]string `json:"environment"`
	RemoveEnvironment []string          `json:"remove_environment"`
}
type ProcessResult struct {
	Stdout string `json:"stdout"`
	Stderr string `json:"stderr"`
	Status int    `json:"status"`
}

func (c *Context) Exec(request ProcessRequest) (*ProcessResult, error) {
	if err := c.Checkpoint(); err != nil {
		return nil, err
	}
	if len(request.Argv) == 0 {
		return nil, invalid("argv must not be empty")
	}
	for _, arg := range request.Argv {
		if strings.ContainsRune(arg, 0) {
			return nil, invalid("argv contains NUL")
		}
	}
	var nonce [16]byte
	if _, err := rand.Read(nonce[:]); err != nil {
		return nil, err
	}
	id := hex.EncodeToString(nonce[:])
	response := filepath.Join(filepath.Dir(c.Request.EventsPath), "host-"+id+".json")
	environment := request.Environment
	if environment == nil {
		environment = map[string]string{}
	}
	remove := request.RemoveEnvironment
	if remove == nil {
		remove = []string{}
	}
	err := c.send(map[string]any{"protocol": 1, "kind": "host_request", "id": id, "service": "process", "argv": request.Argv, "cwd": request.Cwd, "environment": environment, "remove_environment": remove})
	if err != nil {
		return nil, err
	}
	for {
		if err := c.Checkpoint(); err != nil {
			return nil, err
		}
		file, err := os.Open(response)
		if os.IsNotExist(err) {
			time.Sleep(20 * time.Millisecond)
			continue
		}
		if err != nil {
			return nil, err
		}
		bytes, err := io.ReadAll(io.LimitReader(file, MaxResponseBytes+1))
		closeErr := file.Close()
		_ = os.Remove(response)
		if err != nil {
			return nil, err
		}
		if closeErr != nil {
			return nil, closeErr
		}
		if len(bytes) > MaxResponseBytes {
			return nil, invalid("host response exceeded 8 MiB")
		}
		var frame struct {
			Protocol int            `json:"protocol"`
			Kind     string         `json:"kind"`
			ID       string         `json:"id"`
			Error    *string        `json:"error"`
			Result   *ProcessResult `json:"result"`
		}
		if err := json.Unmarshal(bytes, &frame); err != nil {
			return nil, err
		}
		if frame.Protocol != 1 || frame.Kind != "host_response" || frame.ID != id {
			return nil, invalid("invalid host response frame")
		}
		if frame.Error != nil {
			return nil, &ProviderError{"FUNC004", "packages.reported_error", *frame.Error}
		}
		if frame.Result == nil {
			return nil, invalid("host response missing result")
		}
		return frame.Result, nil
	}
}

type ProviderError struct {
	Code    string
	Key     string
	Message string
}

func (e *ProviderError) Error() string { return e.Message }
func invalid(message string) error {
	return &ProviderError{"FUNC001", "packages.invalid_request", message}
}

type ErrorDescriptor struct {
	Code    string
	Key     string
	Summary string
}

func (e ErrorDescriptor) Error(detail string) *ProviderError {
	message := e.Summary
	if detail != "" {
		message = fmt.Sprintf("%s: %s", message, detail)
	}
	return &ProviderError{e.Code, e.Key, message}
}
