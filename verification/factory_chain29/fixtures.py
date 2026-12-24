"""Inert ordinary named factory-chain source controls; type-check but never run."""
GO_EMBED='package p\ntype Base struct{}\nfunc (*Base) Work(){}\ntype W struct{ *Base }\nfunc New() W{return W{&Base{}}}\nfunc caller(){New().Work()}\n'
GO_ARGS='package p\ntype Config struct{}\ntype W struct{}\nfunc (*W) Work(c Config){}\nfunc New(c Config) *W{return &W{}}\nfunc caller(){New(Config{}).Work(Config{})}\n'
RUST_ARGS='struct C;\nstruct W{n:i32}\nimpl W {fn new(c:C)->Self { W{n:1} } fn work(&self,c:C){}}\nfn caller(){W::new(C).work(C);}\n'
RUST_TRAIT='struct W { n:i32 }\nimpl W {fn new()->Self{W{n:1}}}\ntrait Draw {fn draw(&self){}}\nimpl Draw for W{}\nfn caller(){W::new().draw()}\n'
# Each value: exact sources, actual compiler acceptance, expected compiler member
# (when valid), scoped graph member. None graph is conservative abstention.
def variants():
 def g(s,c=True,m='Base::Work',graph=True):return ({'source.go':s},c,m if c else None,m if c and graph else None)
 def r(s,c=True,m='W::work',graph=True):return ({'source.rs':s},c,m if c else None,m if c and graph else None)
 return {
  'go-pointer-embedded-value':g(GO_EMBED),
  'go-split-pointer-embedding':({'provider.go':'package p\ntype Base struct{}\nfunc (*Base) Work(){}\n','embedding.go':'package p\ntype W struct{ *Base }\n','factory.go':'package p\nfunc New() W{return W{&Base{}}}\n','consumer.go':'package p\nfunc caller(){New().Work()}\n'},True,'Base::Work','Base::Work'),
  'go-value-embedded-value':g(GO_EMBED.replace('struct{ *Base }','struct{ Base }').replace('W{&Base{}}','W{Base{}}'),False),
  'go-pointer-result':g(GO_EMBED.replace('New() W{return W','New() *W{return &W')),
  'go-nested-pointer-embedding':g(GO_EMBED.replace('type W struct{ *Base }','type Mid struct{ *Base }\ntype W struct{ Mid }').replace('W{&Base{}}','W{Mid{&Base{}}}')),
  'go-pointer-to-value-embedding':g(GO_EMBED.replace('type W struct{ *Base }','type Mid struct{ Base }\ntype W struct{ *Mid }').replace('W{&Base{}}','W{&Mid{Base{}}}')),
  'go-ambiguous-promotion':g(GO_EMBED.replace('type W struct{ *Base }','type Left struct{ *Base }\ntype Right struct{ *Base }\ntype W struct{ Left; Right }').replace('W{&Base{}}','W{Left{&Base{}},Right{&Base{}}}'),False),
  'go-interface-competing-selector':g(GO_EMBED.replace('type W struct{ *Base }','type Contract interface{ Work() }\ntype W struct{ Contract; *Base }').replace('W{&Base{}}','W{nil,&Base{}}'),False),
  'go-interface-competing-pointer-result':g(GO_EMBED.replace('type W struct{ *Base }','type Contract interface{ Work() }\ntype W struct{ Contract; *Base }').replace('W{&Base{}}','W{nil,&Base{}}').replace('New() W{return W','New() *W{return &W'),False),
  'go-nearest-over-embedded-interface':g(GO_EMBED.replace('type W struct{ *Base }','type Contract interface{ Work() }\ntype W struct{ Contract; *Base }').replace('W{&Base{}}','W{nil,&Base{}}').replace('func New()','func (W) Work(){}\nfunc New()'),True,'W::Work'),
  'go-shadowing-field':g(GO_EMBED.replace('struct{ *Base }','struct{ *Base; Work int }').replace('W{&Base{}}','W{&Base{},0}'),False),
  'go-nearest-member':g(GO_EMBED.replace('func New()', 'func (W) Work(){}\nfunc New()'),True,'W::Work'),
  'go-nearest-incompatible-member':g(GO_EMBED.replace('func New()', 'func (W) Work(n int){}\nfunc New()'),False),
  'go-ordinary-args':g(GO_ARGS,True,'W::Work'),
  'go-missing-factory-arg':g(GO_ARGS.replace('caller(){New(Config{})','caller(){New()'),False,'W::Work'),
  'go-missing-member-arg':g(GO_ARGS.replace('.Work(Config{})','.Work()'),False,'W::Work'),
  'go-extra-factory-arg':g(GO_ARGS.replace('caller(){New(Config{})','caller(){New(Config{},Config{})'),False,'W::Work'),
  'go-extra-member-arg':g(GO_ARGS.replace('.Work(Config{})','.Work(Config{},Config{})'),False,'W::Work'),
  'go-grouped-both-args':g(GO_ARGS.replace('Work(c Config)','Work(a,b Config)').replace('New(c Config)','New(a,b Config)').replace('caller(){New(Config{}).Work(Config{})','caller(){New(Config{},Config{}).Work(Config{},Config{})'),True,'W::Work'),
  'go-variadic-factory':g(GO_ARGS.replace('New(c Config)','New(c ...Config)'),True,'W::Work',False),
  'go-variadic-member':g(GO_ARGS.replace('Work(c Config)','Work(c ...Config)'),True,'W::Work',False),
  'go-tuple-expansion':g(GO_ARGS.replace('New(c Config)','New(a,b Config)').replace('func caller()','func pair()(Config,Config){return Config{},Config{}}\nfunc caller()').replace('caller(){New(Config{})','caller(){New(pair())'),True,'W::Work',False),
  'rust-ordinary-args':r(RUST_ARGS),
  'rust-missing-factory-arg':r(RUST_ARGS.replace('caller(){W::new(C)','caller(){W::new()'),False),
  'rust-missing-member-arg':r(RUST_ARGS.replace('.work(C)','.work()'),False),
  'rust-extra-factory-arg':r(RUST_ARGS.replace('caller(){W::new(C)','caller(){W::new(C,C)'),False),
  'rust-extra-member-arg':r(RUST_ARGS.replace('.work(C)','.work(C,C)'),False),
  'rust-grouped-ordinary-two':r(RUST_ARGS.replace('new(c:C)','new(a:C,b:C)').replace('work(&self,c:C)','work(&self,a:C,b:C)').replace('caller(){W::new(C).work(C)','caller(){W::new(C,C).work(C,C)')),
  'rust-conditional-parameter':r(RUST_ARGS.replace('new(c:C)','new(#[cfg(any())] c:C)').replace('caller(){W::new(C)','caller(){W::new()'),True,'W::work',False),
  'rust-conditional-member':r(RUST_ARGS.replace('} fn work','}\n#[cfg(any())]\nfn work'),False),
  'rust-trait-default':r(RUST_TRAIT,True,'Draw::draw'),
 }
