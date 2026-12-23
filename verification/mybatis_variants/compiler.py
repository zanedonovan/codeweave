"""Pinned library interpretation, not a JDBC/database/deployment test."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
JAR='93eea616ae355751bd5fbabb57f0732713fbe79f3196f33c51a0aeeb4255862a'
def sha(p):
    with open(p,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(jar):
    assert sha(jar)==JAR,'expected official org.mybatis:mybatis:3.5.19 Maven Central artifact'
    fixture=H/'MapperProbe.java'
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(['javac','-proc:none','-cp',str(jar),'-d',d,fixture],check=True,capture_output=True,timeout=40)
        output=subprocess.check_output(['java','-cp',os.pathsep.join([d,str(jar)]),'MapperProbe'],text=True,timeout=20)
        pairs=[s.split()for s in output.splitlines()]
        expected={(shape,db):('pg_column' if db=='pg' else 'missing-fragment' if shape=='only-pg' else 'generic_column') for shape in ('only-pg','fallback','fallback-reversed','nested') for db in ('null','mysql','pg')}
        expected.update({('mismatch','mysql'):'missing-fragment',('qualified-alias','pg'):'pg_column',('empty-override','pg'):'empty'})
        assert len(pairs)==len(expected) and {(s,d):r for s,d,r in pairs}==expected
        return dict(maven='org.mybatis:mybatis:3.5.19',jar_url='https://repo.maven.apache.org/maven2/org/mybatis/mybatis/3.5.19/mybatis-3.5.19.jar',jar_sha256=JAR,fixture_sha256=sha(fixture),driver_sha256=sha(__file__),class_sha256=sha(Path(d)/'MapperProbe.class'),javac=subprocess.check_output(['javac','-version'],text=True).strip(),asserted_observations=pairs,scope='Bundled DTD and real XMLMapperBuilder, Configuration and BoundSql with synthetic static SQL literals. No JDBC, data source, server or SQL execution.')
if __name__=='__main__':
    jar,out=map(lambda a:Path(a).resolve(),sys.argv[1:]);result=measure(jar);out.write_text(json.dumps(result,indent=2)+'\n');print(len(result['asserted_observations']))
