-module(runner).
-export([run/2, wrong/2, self_call/1]).

run(Mod, Arg) ->
    Mod:handle_thing(Arg).

wrong(Mod, Arg) ->
    Mod:handle_thing(Arg, extra).

self_call(X) ->
    ?MODULE:handle_thing(X).
