-module(worker_behaviour).

-callback handle_thing(Arg :: term()) -> ok | {error, term()}.
-callback init(list()) -> {ok, term()}.

-export([dispatch/2]).

dispatch(Mod, Arg) ->
    Mod:handle_thing(Arg).
