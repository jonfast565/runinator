require 'json'
require 'securerandom'
require 'fileutils'

module Runinator
  class ProviderError < StandardError
    attr_reader :code, :key
    def initialize(code, key, message)
      @code, @key = code, key
      super(message)
    end
  end
  ErrorDescriptor = Struct.new(:code, :key, :summary) do
    def error(detail = nil)
      ProviderError.new(code, key, detail ? "#{summary}: #{detail}" : summary)
    end
  end
  def self.invalid(message)
    raise ProviderError.new('FUNC001', 'packages.invalid_request', message)
  end
  def self.validate(type, value, location = 'value')
    tag = type.fetch('type')
    valid = case tag
    when 'any' then true
    when 'null' then value.nil?
    when 'string' then value.is_a?(String)
    when 'boolean' then value == true || value == false
    when 'integer' then value.is_a?(Integer)
    when 'number' then value.is_a?(Numeric) && value.finite?
    when 'enum' then type.fetch('values').any? { |item| item.class == value.class && item == value }
    when 'union'
      type.fetch('variants').each do |variant|
        begin
          return validate(variant, value, location)
        rescue ProviderError
        end
      end
      false
    when 'array'
      invalid("#{location}: expected array") unless value.is_a?(Array)
      return value.each_with_index.map { |item, index| validate(type.fetch('items'), item, "#{location}[#{index}]") }
    when 'map', 'struct'
      invalid("#{location}: expected object") unless value.is_a?(Hash)
      result = {}
      fields = type.fetch('fields', {})
      fields.each do |name, field|
        next if value.key?(name)
        if field.key?('default_value')
          result[name] = validate(field.fetch('ty'), field['default_value'], "#{location}.#{name}")
        elsif field['required']
          invalid("#{location}.#{name}: required field is missing")
        end
      end
      value.each do |name, item|
        field = tag == 'map' ? type['values'] : fields.dig(name, 'ty') || type['additional']
        invalid("#{location}.#{name}: unknown field") unless field && name.is_a?(String)
        result[name] = validate(field, item, "#{location}.#{name}")
      end
      return result
    else
      invalid("#{location}: unsupported type #{tag}")
    end
    invalid("#{location}: expected #{tag}") unless valid
    JSON.generate(value, allow_nan: false)
    value
  end
  def self.record(fields, defaults = false)
    {'type' => 'struct', 'fields' => fields.to_h do |field|
      item = {'ty' => field.fetch('type'), 'required' => defaults ? field.fetch('required', false) : true}
      item['default_value'] = field['default_value'] if field.key?('default_value')
      [field.fetch('name'), item]
    end}
  end
  ProcessResult = Struct.new(:stdout, :stderr, :status, keyword_init: true)
  class Context
    attr_reader :request
    def initialize(request, emit = nil)
      @request = request
      @started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
      @emit = emit || ->(frame) { STDOUT.puts(JSON.generate(frame, allow_nan: false)); STDOUT.flush }
      @mutex = Mutex.new
    end
    def workspace; request['workspace_path']; end
    def idempotency_key; request['idempotency_key']; end
    def deadline_seconds
      remaining = request.fetch('timeout_secs') - (Process.clock_gettime(Process::CLOCK_MONOTONIC) - @started)
      raise ProviderError.new('FUNC005', 'packages.invocation_timeout', 'invocation deadline expired') unless remaining.finite? && remaining > 0
      remaining
    end
    def checkpoint
      raise ProviderError.new('FUNC006', 'packages.invocation_canceled', 'invocation canceled') if File.exist?(File.join(File.dirname(request.fetch('events_jsonl_path')), 'cancel.signal'))
      deadline_seconds
      nil
    end
    def operation_key(explicit = nil)
      key = explicit || idempotency_key
      Runinator.invalid('an idempotency key is required') unless key.is_a?(String) && !key.strip.empty?
      key
    end
    def send_frame(frame); @mutex.synchronize { @emit.call(frame) }; end
    def emit(event); checkpoint; send_frame({'protocol'=>1, 'kind'=>'event', 'event'=>event}); end
    def message(text); emit({'type'=>'message', 'message'=>text}); end
    def progress(kind, payload = nil); emit({'type'=>'progress', 'kind'=>kind, 'payload'=>payload}); end
    def artifact(name, content, mime_type: 'application/octet-stream', metadata: {})
      Runinator.invalid('artifact name must be a filename') if name.empty? || ['.', '..'].include?(name) || name.match?(/[\/\\\x00]/)
      checkpoint
      FileUtils.mkdir_p(request.fetch('artifact_dir'))
      target = File.join(request['artifact_dir'], name)
      File.open(target, File::WRONLY | File::CREAT | File::EXCL, 0600) { |file| file.binmode; file.write(content) }
      emit({'type'=>'artifact', 'name'=>name, 'uri'=>target, 'size_bytes'=>File.size(target), 'mime_type'=>mime_type, 'metadata'=>metadata})
      target
    end
    def exec(argv, cwd: nil, environment: {}, remove_environment: [])
      checkpoint
      Runinator.invalid('invalid argv') unless argv.is_a?(Array) && !argv.empty? && argv.all? { |arg| arg.is_a?(String) && !arg.include?("\0") }
      id = SecureRandom.hex(16)
      response = File.join(File.dirname(request.fetch('events_jsonl_path')), "host-#{id}.json")
      send_frame({'protocol'=>1, 'kind'=>'host_request', 'id'=>id, 'service'=>'process', 'argv'=>argv, 'cwd'=>cwd, 'environment'=>environment, 'remove_environment'=>remove_environment})
      until File.exist?(response); checkpoint; sleep([0.02, deadline_seconds].min); end
      checkpoint
      bytes = File.binread(response, 8 * 1024 * 1024 + 1)
      File.delete(response)
      Runinator.invalid('host response exceeded 8 MiB') if bytes.bytesize > 8 * 1024 * 1024
      frame = JSON.parse(bytes)
      Runinator.invalid('invalid host response frame') unless frame['protocol'] == 1 && frame['kind'] == 'host_response' && frame['id'] == id
      raise ProviderError.new('FUNC004', 'packages.reported_error', frame['error']) if frame.key?('error')
      value = frame.fetch('result')
      ProcessResult.new(stdout: value.fetch('stdout'), stderr: value.fetch('stderr'), status: value.fetch('status'))
    end
  end
  class Registry
    def initialize; @actions = {}; end
    def register(name, &handler)
      Runinator.invalid("duplicate export #{name}") if @actions.key?(name)
      @actions[name] = handler
    end
    def invoke(name, payload, manifest)
      Runinator.invalid('unsupported invocation protocol') unless payload['protocol'] == 1 && payload['kind'] == 'invoke'
      declaration = manifest.fetch('exports').find { |item| item['handler'] == name }
      Runinator.invalid("unknown export #{name}") unless declaration && @actions[name]
      input = Runinator.validate(Runinator.record(declaration.fetch('input'), true), payload.fetch('input'), 'input')
      result = @actions[name].call(input, Context.new(payload.fetch('context').fetch('request')))
      wire = result.nil? ? {} : result.is_a?(Hash) ? result : {'result'=>result}
      begin
        schema = Runinator.record(declaration.fetch('output'))
        schema['additional'] = {'type'=>'any'} if declaration['open_results']
        Runinator.validate(schema, wire, 'output')
      rescue ProviderError => error
        raise ProviderError.new('FUNC007', 'packages.invalid_output', error.message)
      end
    end
    def run
      output = ENV.fetch('RUNINATOR_OUTPUT')
      begin
        bytes = File.binread(ENV.fetch('RUNINATOR_INPUT'), 8 * 1024 * 1024 + 1)
        Runinator.invalid('invocation input exceeded 8 MiB') if bytes.bytesize > 8 * 1024 * 1024
        manifest = JSON.parse(File.read(File.join(ENV.fetch('RUNINATOR_PACKAGE'), 'runinator-package.json')))
        result = invoke(ENV.fetch('RUNINATOR_HANDLER'), JSON.parse(bytes), manifest)
        File.write(output, JSON.generate(result, allow_nan: false))
      rescue StandardError => error
        target = File.join(File.dirname(output), 'error.json')
        frame = {'protocol'=>1, 'kind'=>'error', 'code'=>error.respond_to?(:code) ? error.code : 'FUNC004', 'key'=>error.respond_to?(:key) ? error.key : 'packages.reported_error', 'message'=>error.message[0,8192]}
        File.write(target + '.partial', JSON.generate(frame)); File.rename(target + '.partial', target)
        raise
      end
    end
  end
end
