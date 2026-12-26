"""Pure synthetic controls; no product or hosted observation here."""
import copy,json,unittest
from pathlib import Path
import public_mcp_lane as L
import public_mcp_profiles as P
class PublicMcp(unittest.TestCase):
    def row(self):
        title='synthetic title'
        case={'file':'node-file-view.test.ts','line':66,'title':title,'expect_sites':5}
        root=Path('/tmp/candidate/native')
        db=str(root/'temp/public-mcp-db-1/index.sqlite');src=str(root/'temp/fixture')
        prefix=['--db',db,'--repo','controlled'];rev='cg1-ast:'+'b'*64
        source={'a.ts':'a'*64};held={'repo':[{'revision':rev}],'files':source}
        pub={'repo':'controlled','revision':rev,'published':True}
        sent=[{'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'public-navigation-replay','version':'1'}}},
              {'jsonrpc':'2.0','method':'notifications/initialized'},
              {'jsonrpc':'2.0','id':2,'method':'tools/list','params':{}},
              {'jsonrpc':'2.0','id':3,'method':'tools/call','params':{'name':'spannercg_node','arguments':{'file':'b.ts'}}}]
        payload=json.dumps({'repo':'controlled','revision':rev,'found':False})
        results=[{'protocolVersion':'2025-11-25'},{'tools':[{'name':'spannercg_node'}]},{'content':[{'type':'text','text':payload}]}]
        rx=[json.dumps({'jsonrpc':'2.0','id':i,'result':r}) for i,r in enumerate(results,1)]
        row=dict(title=title,pid=123,executable=str(root.parent/'codeweave'),sourceRoot=src,db=db,source=source,publication={'argv':[*prefix,'--json','index',src],'stdout':json.dumps(pub),'stderr':'','rc':0,'value':pub},
          revision=rev,persistedBefore=copy.deepcopy(held),persistedAfter=copy.deepcopy(held),archiveArgs=[*prefix,'serve','--mcp','--tools','all'],
          sent=sent,received=rx,stderr='',stdoutBytes=sum(len(t.encode())+1 for t in rx),stderrBytes=0,rc=0,response_sha256=L.sha(payload))
        return root,case,row
    def parse(self,root,case,row):
        return L.trace((json.dumps(row)+'\n').encode(),[case],root)
    def test_exact_trace_and_wrong_scope(self):
        root,case,row=self.row()
        self.assertEqual(self.parse(root,case,row)[case['title']],row)
        for key,value in [('rc',1),('db','/outside/index.sqlite'),('stdoutBytes',row['stdoutBytes']+1),('response_sha256','0'*64)]:
            with self.subTest(key=key):
                bad=copy.deepcopy(row);bad[key]=value
                with self.assertRaises((ValueError,KeyError)):self.parse(root,case,bad)
    def test_request_and_revision_are_bound(self):
        root,case,row=self.row()
        bad=copy.deepcopy(row);bad['sent'][3]['params']['arguments']={'file':'decoy.ts'}
        with self.assertRaises(ValueError):self.parse(root,case,bad)
        bad=copy.deepcopy(row);bad['persistedAfter']['repo'][0]['revision']='foreign'
        with self.assertRaises(ValueError):self.parse(root,case,bad)
    def test_no_vacuous_green_and_helper_only(self):
        ref={'observed_body_assertion_calls':1,'status':'passed'}
        self.assertIsNotNone(L.qualification({'file':'explore-blast-radius.test.ts','line':117},ref,ref,{}))
        self.assertIsNotNone(L.qualification({'file':'explore-nl-stopword-collision.test.ts','line':109},ref,dict(ref,observed_body_assertion_calls=0),{}))
        self.assertIsNone(L.qualification({'file':'node-file-view.test.ts','line':66},ref,ref,{}))
        self.assertIsNotNone(L.qualification({'file':'node-file-view.test.ts','line':66},ref,ref,None))

    def explore_row(self,file,line,source,slug='fixture'):
        root,case,row=self.row()
        case.update(file=file,line=line,title='synthetic '+str(line))
        db=str(root/'temp'/('public-mcp-db-'+slug)/'index.sqlite');src=str(root/'temp'/slug)
        prefix=['--db',db,'--repo','controlled'];row.update(title=case['title'],sourceRoot=src,db=db,source=source)
        row['publication']['argv']=[*prefix,'--json','index',src]
        row['archiveArgs']=[*prefix,'serve','--mcp']
        for k in ('persistedBefore','persistedAfter'):row[k]['files']=copy.deepcopy(source)
        row['sent'][3]['params']={'name':'spannercg_explore','arguments':L.REQUESTS[file,line]}
        frame=json.loads(row['received'][1]);frame['result']['tools']=[{'name':'spannercg_explore'}]
        row['received'][1]=json.dumps(frame);row['stdoutBytes']=sum(len(t.encode())+1 for t in row['received'])
        if line==230:row['lineNumbers']='0'
        return root,case,row
    def parse_many(self,root,cases,rows):
        return L.trace(b''.join((json.dumps(r)+'\n').encode() for r in rows),cases,root)
    def test_budget_one_publication_and_exact_line_number_flag(self):
        file='explore-output-budget.test.ts';source={n:'a'*64 for n in L.BUDGET_FILES}
        root,a,x=self.explore_row(file,222,source);_,b,y=self.explore_row(file,230,source)
        self.assertEqual(len(self.parse_many(root,[a,b],[x,y])),2)
        for bad in (dict(y,lineNumbers='1'),{k:v for k,v in y.items() if k!='lineNumbers'}):
            with self.assertRaises(ValueError):self.parse_many(root,[a,b],[x,bad])
        _,_,different=self.explore_row(file,230,source,'separate-fixture')
        with self.assertRaisesRegex(ValueError,'one original publication'):self.parse_many(root,[a,b],[x,different])
        with self.assertRaises(ValueError):self.parse_many(root,[a,b],[dict(x,lineNumbers='0'),y])
    def test_dynamic_fixture_ownership_and_vacuous_green_controls(self):
        file='dynamic-boundaries.test.ts';source={n:'a'*64 for n in L.DYNAMIC_FILES[272]}
        root,a,x=self.explore_row(file,272,source);_,b,y=self.explore_row(file,379,source,'separate')
        self.assertEqual(len(self.parse_many(root,[a,b],[x,y])),2)
        _,_,reused=self.explore_row(file,379,source)
        with self.assertRaisesRegex(ValueError,'reused dynamic fixture'):self.parse_many(root,[a,b],[x,reused])
        ref={'observed_body_assertion_calls':1,'status':'passed'}
        for f,l in ((file,394),*(('explore-output-budget.test.ts',n) for n in (204,230,243,252))):
            case={'file':f,'line':l}
            self.assertIsNotNone(L.qualification(case,ref,ref,{}))
            self.assertIsNone(L.qualification(case,ref,dict(ref,status='failed'),{}))
    def test_previous_profiles_remain_exact_and_disjoint(self):
        profiles=P.profiles()
        self.assertEqual({name:spec['declarations'] for name,spec in profiles.items()},
                         {P.NODE:9,P.EXPLORE:11,P.DYNAMIC:9,P.BUDGET:6})
        ids=[(file,line) for spec in profiles.values() for file,lines in spec['sites'].items() for line in lines]
        self.assertEqual(len(ids),len(set(ids)))
