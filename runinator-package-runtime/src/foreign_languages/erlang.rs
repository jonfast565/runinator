use super::ForeignLanguageAdapter;

pub(super) static ERLANG: Erlang = Erlang;

pub(super) struct Erlang;

impl ForeignLanguageAdapter for Erlang {
    fn canonical(&self) -> &'static str {
        "erlang"
    }

    fn source_filename(&self) -> &'static str {
        "foreign.erl"
    }

    fn runner_filename(&self) -> &'static str {
        "runinator_runner.escript"
    }

    fn runner_source(&self) -> &'static str {
        r#"#!/usr/bin/env escript
%%! -noshell
-mode(compile).

main(_Arguments) ->
    {module, foreign} = code:load_abs("/work/foreign"),
    {ok, ContextBytes} = file:read_file(os:getenv("RUNINATOR_CONTEXT")),
    Context = jiffy:decode(ContextBytes, [return_maps]),
    Result = foreign:runinator_main(Context),
    ok = file:write_file(os:getenv("RUNINATOR_OUTPUT"), jiffy:encode(Result)).

"#
    }
}
