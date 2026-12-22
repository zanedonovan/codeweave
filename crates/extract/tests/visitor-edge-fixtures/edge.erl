-module(edge).
-compile(export_all).
-define(CHANNEL, edge_channel).
-define(ALIAS, ?MISSING).
-define(NOTSTATIC(X), X+1).
f(M,F) -> M:F(), F(), fun M:F/0, fun ?MODULE:f/2, fun maps:get/2,
  gen_server:cast(?MODULE,ping), gen_server:call({global,service}, ping),
  gen_server:call(?ALIAS,ping), gen_server:cast({via, registry, server}, ping),
  timer:apply_after(7,M,F,[]), proc_lib:start(edge,f,[]), spawn(?ALIAS,F,[]),
  {'not_application', 1}.
