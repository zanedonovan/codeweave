"""Exact prior literal and authored inert, framework-bound action controls."""
from baseline import fixture
# Desired three terminal source relationships in (login,hardReset,in-store) order.
def cases(up):
 f=fixture(up)['files'];s=f['store.ts'];c=f['caller.ts'];p=f['package.json'];base=dict(f)
 def v(store=s,caller=c,manifest=p,accepted=True,wanted=(True,True,True),extra=None,run='ordinary'):
  return ({'store.ts':store,'caller.ts':caller,**({'package.json':manifest}if manifest is not None else{}),**(extra or {})},accepted,wanted,run)
 out={
 'original-140':v(),
 'explicit-import-and-destructure-alias':v(s.replace("{ create }","{ create as build }").replace('create<S>','build<S>'),c.replace('{ useStore }','{ useStore as chosen }').replace('useStore.getState()','chosen.getState()').replace('{ fetchUser }','{ fetchUser: load }').replace('await fetchUser()','await load()')),
 'single-block-return':v(s.replace('=> ({\n','=> { return {\n',1).replace('}))','}})')),
 'two-stores-same-action-names':v(extra={'decoy.ts':s.replace('useStore','otherStore')},run='decoy'),
 'local-destructuring-rebound':v(caller=c.replace('const { fetchUser }','let { fetchUser }').replace('  await fetchUser()','  fetchUser = async () => {}; await fetchUser()'),wanted=(False,True,True),run='login-zero'),
 'local-getter-shadow':v(store=s.replace('fetchUser: async () => { get().reset() }','fetchUser: async () => { const get = () => ({ reset: () => {} }); get().reset() }'),wanted=(True,True,False),run='login-zero'),
 'observable-state-action-replacement':v(caller=c.replace('  useStore.getState().reset()','  useStore.setState({reset: () => {}}); useStore.getState().reset()'),wanted=(False,False,False),run='replace'),
 'observable-getState-replacement':v(caller=c.replace('  useStore.getState().reset()','  useStore.getState = () => ({fetchUser: async()=>{}, reset:()=>{}}); useStore.getState().reset()'),wanted=(False,False,False),run='getter-replace'),
 'computed-action-key':v(store=s.replace('  reset: () => set({}),',"  ['reset']: () => set({}),"),wanted=(False,False,False)),
 'unknown-object-spread':v(store=s.replace('  reset: () => set({}),','  ...{ reset: () => set({}) },'),wanted=(False,False,False)),
 'escaped-initializer-setter':v(store=s.replace('reset: () => set({})','reset: () => {const replace = set; replace({})}'),wanted=(False,False,False)),
 'wrong-member-arity':v(caller=c.replace('useStore.getState().reset()','useStore.getState().reset(1)'),accepted=False,wanted=(True,False,True),run=None),
 'type-only-store-import':v(caller=c.replace('import { useStore }','import type { useStore }'),accepted=False,wanted=(False,False,True),run=None),
 'missing-declared-dependency':v(manifest='{"name":"t"}\n',wanted=(False,False,False)),
 'nested-package-boundary':({'store.ts':s,'package.json':p,'nested/caller.ts':c.replace("'./store'","'../store'"),'nested/package.json':'{"name":"nested","dependencies":{"zustand":"^4"}}\n'},True,(False,False,True),'nested'),
 }
 return out
