package runinator

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"reflect"
	"strings"
)

type Action[I, O any] func(I, *Context) (O, error)
type invocation struct {
	Protocol int             `json:"protocol"`
	Kind     string          `json:"kind"`
	Input    json.RawMessage `json:"input"`
	Context  struct {
		Request InvocationRequest `json:"request"`
	} `json:"context"`
}
type Registry struct {
	actions map[string]func(json.RawMessage, *Context) (any, error)
}

func NewRegistry() *Registry {
	return &Registry{actions: make(map[string]func(json.RawMessage, *Context) (any, error))}
}
func Register[I, O any](registry *Registry, name string, handler Action[I, O]) error {
	if _, exists := registry.actions[name]; exists {
		return invalid("duplicate export " + name)
	}
	registry.actions[name] = func(input json.RawMessage, context *Context) (any, error) {
		var value I
		if err := validateNative(reflect.TypeOf(value), input, "input"); err != nil {
			return nil, err
		}
		decoder := json.NewDecoder(bytes.NewReader(input))
		decoder.DisallowUnknownFields()
		if err := decoder.Decode(&value); err != nil {
			return nil, invalid(err.Error())
		}
		result, err := handler(value, context)
		if err != nil {
			return nil, err
		}
		encoded, err := json.Marshal(result)
		if err != nil {
			return nil, &ProviderError{"FUNC007", "packages.invalid_output", err.Error()}
		}
		if err := validateNative(reflect.TypeOf(result), encoded, "output"); err != nil {
			return nil, &ProviderError{"FUNC007", "packages.invalid_output", err.Error()}
		}
		kind := reflect.TypeOf(result)
		if kind == nil {
			return map[string]any{}, nil
		}
		for kind.Kind() == reflect.Pointer {
			kind = kind.Elem()
		}
		if kind.Kind() == reflect.Struct || kind.Kind() == reflect.Map {
			return result, nil
		}
		return map[string]any{"result": result}, nil
	}
	return nil
}
func validateNative(ty reflect.Type, data []byte, location string) error {
	if ty == nil {
		return invalid(location + ": missing concrete type")
	}
	if ty.Kind() == reflect.Pointer {
		if bytes.Equal(bytes.TrimSpace(data), []byte("null")) {
			return nil
		}
		return validateNative(ty.Elem(), data, location)
	}
	if bytes.Equal(bytes.TrimSpace(data), []byte("null")) {
		return invalid(location + ": unexpected null")
	}
	switch ty.Kind() {
	case reflect.Struct:
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(data, &fields); err != nil {
			return invalid(location + ": expected object")
		}
		known := map[string]bool{}
		for index := 0; index < ty.NumField(); index++ {
			field := ty.Field(index)
			if !field.IsExported() {
				continue
			}
			tag := strings.Split(field.Tag.Get("json"), ",")
			name := tag[0]
			if name == "-" {
				continue
			}
			if name == "" {
				name = field.Name
			}
			known[name] = true
			item, exists := fields[name]
			optional := field.Type.Kind() == reflect.Pointer || strings.Contains(field.Tag.Get("json"), ",omitempty")
			if !exists {
				if !optional {
					return invalid(location + "." + name + ": required field is missing")
				}
				continue
			}
			if err := validateNative(field.Type, item, location+"."+name); err != nil {
				return err
			}
		}
		for name := range fields {
			if !known[name] {
				return invalid(location + "." + name + ": unknown field")
			}
		}
	case reflect.Slice, reflect.Array:
		var items []json.RawMessage
		if err := json.Unmarshal(data, &items); err != nil {
			return invalid(location + ": expected array")
		}
		if ty.Kind() == reflect.Array && len(items) != ty.Len() {
			return invalid(location + ": wrong array length")
		}
		for index, item := range items {
			if err := validateNative(ty.Elem(), item, fmt.Sprintf("%s[%d]", location, index)); err != nil {
				return err
			}
		}
	case reflect.Map:
		if ty.Key().Kind() != reflect.String {
			return invalid(location + ": map keys must be strings")
		}
		var items map[string]json.RawMessage
		if err := json.Unmarshal(data, &items); err != nil {
			return invalid(location + ": expected map")
		}
		for key, item := range items {
			if err := validateNative(ty.Elem(), item, location+"."+key); err != nil {
				return err
			}
		}
	case reflect.Interface:
		if !json.Valid(data) {
			return invalid(location + ": invalid JSON")
		}
	default:
		target := reflect.New(ty).Interface()
		if err := json.Unmarshal(data, target); err != nil {
			return invalid(location + ": " + err.Error())
		}
	}
	return nil
}
func (r *Registry) Invoke(handler string, payload []byte) (any, error) {
	var envelope invocation
	if err := json.Unmarshal(payload, &envelope); err != nil {
		return nil, invalid(err.Error())
	}
	if envelope.Protocol != 1 || envelope.Kind != "invoke" {
		return nil, invalid("unsupported invocation protocol")
	}
	fn := r.actions[handler]
	if fn == nil {
		return nil, invalid("unknown export " + handler)
	}
	return fn(envelope.Input, NewContext(envelope.Context.Request))
}
func (r *Registry) Run() error {
	file, err := os.Open(os.Getenv("RUNINATOR_INPUT"))
	if err != nil {
		return err
	}
	payload, err := io.ReadAll(io.LimitReader(file, MaxResponseBytes+1))
	_ = file.Close()
	if err != nil {
		return err
	}
	if len(payload) > MaxResponseBytes {
		return invalid("invocation input exceeded 8 MiB")
	}
	result, err := r.Invoke(os.Getenv("RUNINATOR_HANDLER"), payload)
	if err != nil {
		return r.report(err)
	}
	encoded, err := json.Marshal(result)
	if err != nil {
		return r.report(&ProviderError{"FUNC007", "packages.invalid_output", err.Error()})
	}
	return os.WriteFile(os.Getenv("RUNINATOR_OUTPUT"), encoded, 0600)
}
func (r *Registry) report(err error) error {
	reported := &ProviderError{"FUNC004", "packages.reported_error", err.Error()}
	var provider *ProviderError
	if errors.As(err, &provider) {
		reported = provider
	}
	target := filepath.Join(filepath.Dir(os.Getenv("RUNINATOR_OUTPUT")), "error.json")
	message := []rune(reported.Message)
	if len(message) > 8192 {
		message = message[:8192]
	}
	encoded, _ := json.Marshal(map[string]any{"protocol": 1, "kind": "error", "code": reported.Code, "key": reported.Key, "message": string(message)})
	if writeErr := os.WriteFile(target+".partial", encoded, 0600); writeErr != nil {
		return writeErr
	}
	if renameErr := os.Rename(target+".partial", target); renameErr != nil {
		return renameErr
	}
	return err
}
