"""First-party, inert source variants of the exact pinned R fixture."""
import hashlib
import json
from pathlib import Path
import subprocess

HERE=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
SOURCE_SHA='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'


def sha_bytes(v):
    return hashlib.sha256(v).hexdigest()


def sha(p):
    return sha_bytes(p.read_bytes())


def original(up):
    raw=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
    assert sha_bytes(raw)==SOURCE_SHA
    return json.loads(subprocess.check_output(['node',HERE/'fixture.cjs',up],input=raw))


def cases(up):
    s=original(up)['source']
    assert s=='Logger <- R6::R6Class("Logger", public = list(log = function() 1))\nuse <- function() { lg <- Logger$new(); lg$log() }\n'
    other='Other <- R6::R6Class("Other", public = list(log = function() 2))\n'
    list_override='list <- function(...) base::list(log=function() 2)\n'
    out={}
    def add(name,source,expect,link,*,extra=None,after=True,generator='Logger',display='Logger',witness=False,error=False):
        files={'svc.R':source}
        order=['svc.R']
        if extra is not None:
            files['setup.R']=extra
            order=['svc.R','setup.R'] if after else ['setup.R','svc.R']
        out[name]=dict(files=files,order=order,result=expect,link=link,generator=generator,
                       display=display,witness=witness,error=error)
    add('original',s,1,True,witness=True)
    add('same_named_decoy',other+s,1,True,witness=True)
    add('display_not_binding',s.replace('Logger <-','Alias <-').replace('Logger$new()','Alias$new()').replace('"Logger"','"Display"'),1,True,generator='Alias',display='Display',witness=True)
    add('qualified_base_list',s.replace('public = list','public = base::list'),1,True,extra=list_override,after=False,witness=True)
    add('unrelated_writes',s,1,True,extra='x <- 2\nx[1] <- 3\n',witness=True)
    add('unicode_coordinates',s.replace('function() 1))\n','function() "🧭")); ').replace('\n','\r\n'),'🧭',True,witness=True)
    add('local_rebind',other+s.replace('lg$log()','lg <- Other$new(); lg$log()'),2,False)
    add('custom_provider','R6Class <- function(...) base::list(new=function() base::list(log=function() 2))\n'+s.replace('R6::R6Class','R6Class'),2,False)
    add('namespace_internal',s.replace('R6::R6Class','R6:::R6Class'),1,False)
    add('initializer',s.replace('list(log','list(initialize=function(){},log'),1,False)
    add('active_binding',s.replace('public = list(log = function() 1)','active = list(log=function(value){function() 2})'),2,False)
    add('private_member',s.replace('public = list','private = list'),'attempt to apply non-function',False,error=True)
    add('computed_member',s.replace('lg$log()','lg[["log"]]()'),1,False)
    add('wrong_arity',s.replace('lg$log()','lg$log(1)'),'unused argument (1)',False,error=True)
    add('list_shadow',s,2,False,extra=list_override,after=False)
    add('operator_shadow',s,2,False,extra='`$` <- function(x,y) function() 2\n')
    add('generator_alias_mutation',s,2,False,extra='alias <- Logger\nalias$set("public","log",function()2,overwrite=TRUE)\n')
    add('duplicate_generator',s,2,False,extra='Logger <- R6::R6Class("Other",public=list(log=function() 2))\n')
    return out
