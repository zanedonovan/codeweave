-module(worker_a).
-behaviour(worker_behaviour).
-export([handle_thing/1, init/1]).

handle_thing(X) -> {ok, X}.
init(_) -> {ok, state}.
