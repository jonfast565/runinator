#!/usr/bin/env escript
-mode(compile).
main(_) ->
 true=code:add_patha(filename:join(os:getenv("RUNINATOR_ENVIRONMENT"),"beams")),
 Actions=runinator:register(#{},<<"greet">>,fun(Input,Context)->
  runinator:message(Context,<<"Preparing greeting">>),
  Name=runinator:get_string(Input,<<"name">>),
  #{<<"message">>=><<"Hello ",Name/binary>>}
 end),
 runinator:run(Actions).
