require_relative '.runinator-sdk/ruby/runinator'
registry = Runinator::Registry.new
registry.register('greet') do |input, context|
 context.message('Preparing greeting')
 {'message' => 'Hello ' + input.fetch('name')}
end
registry.run
