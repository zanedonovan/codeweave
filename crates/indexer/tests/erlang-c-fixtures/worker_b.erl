-module(worker_b).
-behaviour(worker_behaviour).
-export([handle_thing/1, init/1]).

handle_thing(X) -> {done, X}.
init(_) -> {ok, state}.
