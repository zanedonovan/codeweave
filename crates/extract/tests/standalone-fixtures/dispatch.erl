-module(dispatch).
-behaviour(gen_server).
-export([run/2]).
-import(lists, [reverse/1]).
-include("records.hrl").
-define(SERVER, ?MODULE).
-define(OTHER, store).
-define(TRACE(X), log:write(X)).
-define(MARK, 3).
-record(row, {id :: integer(), name}).
-type id() :: integer().
-opaque name() :: atom().
-callback invented(any()) -> none().
%% Public API.
-spec run(term(), term()) -> term().
run(X, M) when is_atom(X) ->
    ?TRACE(X), gen_server:cast(?SERVER, X), gen_server:call(?OTHER, X),
    gen_server:call(M, X), gen_server:send_request(store, X),
    erlang:spawn(?MODULE, local, []), rpc:call(M, target, go, []),
    {fun local/1, fun remote:f/1, ?MODULE:local(X), M:secret(), #row{id=X}};
run(_, _) -> ok.
local(V) -> V#row.id + ?MARK.
