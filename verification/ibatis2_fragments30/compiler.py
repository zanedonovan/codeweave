"""Exact official iBATIS2 2.5/2.7 + MyBatis3 parser controls. No SQL or external XML resolution."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
PIN = '0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
ORIGINAL_SHA = 'e1095c2d1215164a0d44d1585d02b57a37eb662cce23e1b36e0033262376307c'
SOURCE_SHA = '0d0c1e3e000cdfac19a0ed9a2527d7fa58d200c78b7ca403b84373f482e0d117'
ARTIFACTS = {
    'mybatis2-2.5.0.jar': (
        '4806eac20262baa0ca293dd8c4970296dc59075ef76d219974eee948c9ae6f44',
        '60840113d77e3cb12c59a440f03be3f412a849429cfa9fa6fd4864fd38e592a1a2d82afe30ade08e81c09a7b36937ee66f00efe2d999d4317a277e315e554d60'),
    'mybatis2-2.5.0-sources.jar': (
        '6c0bbccf3a91d10a0b83fb624c480158fcee7117650afb4b78d8329715ba5f92',
        '288cb6464142ac5d2d6e8104ed59880a3bb53fed868c757464a9be9170d28f916eec76f1ed3f5ad5573bc9fa3a411c112ce72def698150d55ea7e6213090da2e'),
    'mybatis2-2.7.5.jar': (
        'f399e7924bdafefbd879509eddb5652673352c423bfe89cb8da2e967685e79fa',
        '3d931ad0813699f1e583d355f3d8c4bfde908fcf910cf6f52e6efb8f3e91fe150c09001c266ad66f9b88634e5303e511c35df831b5e17c14701ae48fa7fdee8b'),
    'mybatis2-2.7.5-sources.jar': (
        '55ec5c456ca4b4484bee931588f7020d3491d2a03179de7b90adc4ca470f8404',
        '8cfd67b71647ecb3501bdb18f55635944d80082df0b6b3d2fbb2520a7dcf83f52b185e47ebdd6b941bbb8f3d9c8a2606dcae9c7a1a65a149e0293001e60276c6'),
}
MODERN_SHA = '93eea616ae355751bd5fbabb57f0732713fbe79f3196f33c51a0aeeb4255862a'

def digest(path, algorithm='sha256'):
    with open(path,'rb') as f:
        return hashlib.file_digest(f, algorithm).hexdigest()

def exact_account(up):
    src = subprocess.check_output(['git','-C',str(up),'show',f'{PIN}:__tests__/frameworks-integration.test.ts'])
    assert hashlib.sha256(src).hexdigest() == SOURCE_SHA
    selector=HERE.parent/'quality/original_fixtures.cjs'
    # Fixture scanner is literal AST-only. Its read file must be identical to the pin.
    assert (up/'__tests__/frameworks-integration.test.ts').read_bytes() == src
    rows=json.loads(subprocess.check_output(['node',selector,up,'--framework-integration'],timeout=20))
    selected=[r for r in rows if r['test']=='covers legacy iBatis <sqlMap> statements and keeps same-line vendor-split pairs (#1182)']
    assert len(selected)==1
    data=selected[0]['files']
    assert hashlib.sha256(data['Account.xml'].encode()).hexdigest()==ORIGINAL_SHA
    return data

def expected(version):
    cases={('fixture','Account.xml','-'):ORIGINAL_SHA}
    sql='SELECT id, name, email FROM account WHERE id = ?'
    for mode in ('false','true'):
        same={
            'original': sql if version=='2.5.0' else 'external-dtd-blocked',
            'original-corrected-dtd':sql,
            'local':'SELECT LOCAL','later':'missing',
            'other-first':'duplicate' if mode=='false' else 'SELECT LOCAL',
            'global-first':'duplicate' if mode=='false' else 'SELECT GLOBAL',
            'dotted':'SELECT LOCAL','dotted-short':'SELECT LOCAL','nested-context':'SELECT LOCAL',
            'cdata':'SELECT LOCAL < 4','escaped':'SELECT LOCAL < 4',
            'invalid-comment':'invalid-xml','invalid-token':'invalid-xml',
            'invalid-entity':'invalid-xml','invalid-close':'invalid-xml',
        }
        cases.update({('legacy',k,mode):v for k,v in same.items()})
    cases.update({('modern',k,'-'):v for k,v in {
        'literal':'C x < 4','bad-token':'invalid-xml','bad-entity':'invalid-xml',
        'bad-comment':'invalid-xml','bad-closing':'invalid-xml','cdata':'C x < 4',
        'peer-processing-instruction':'duplicate',
    }.items()})
    return cases

def measure(up, sdk, modern):
    exact_account(up)
    assert digest(modern)==MODERN_SHA
    artifacts={}
    for name,(sha256,sha512) in ARTIFACTS.items():
        p=sdk/name
        assert p.stat().st_size<=1048576
        assert digest(p)==sha256 and digest(p,'sha512')==sha512
        assert (sdk/(name+'.sha256')).read_text().strip()==sha256
        assert (sdk/(name+'.sha512')).read_text().strip()==sha512
        version=name.removeprefix('mybatis2-').split('-')[0].removesuffix('.jar')
        with zipfile.ZipFile(p) as z:
            resource_hashes={k:hashlib.sha256(z.read(k)).hexdigest() for k in z.namelist()
                if k.endswith(('SqlMapParser.java','XMLSqlSource.java','XmlParserState.java','NodeletParser.java',
                               'SqlMapClasspathEntityResolver.java','sql-map-2.dtd'))}
        artifacts[name]=dict(maven='org.mybatis:mybatis2:'+version,
            origin=f'https://repo.maven.apache.org/maven2/org/mybatis/mybatis2/{version}/{name}',
            bytes=p.stat().st_size,sha256=sha256,sha512=sha512,selected_source_hashes=resource_hashes,
            detached_signature_sha256=digest(sdk/(name+'.asc')) if (sdk/(name+'.asc')).is_file() else None,
            detached_signature_signer_verified=False)
    rows={}
    compiled={}
    for version in ('2.5.0','2.7.5'):
        jar=sdk/f'mybatis2-{version}.jar'
        cp=os.pathsep.join(map(str,(jar,modern)))
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(['javac','-proc:none','-cp',cp,'-d',d,HERE/'Account.java',HERE/'LegacyProbe.java'],
                           check=True,capture_output=True,timeout=40)
            output=subprocess.check_output(['java','-Djavax.xml.accessExternalDTD=','-Djavax.xml.accessExternalSchema=',
                            '-cp',os.pathsep.join([d,cp]),'LegacyProbe'],text=True,timeout=40)
            actual=[line.split('\t',3) for line in output.splitlines()]
            assert len(actual)==len(expected(version)) and {tuple(x[:3]):x[3] for x in actual}==expected(version),actual
            compiled[version]={p.name:digest(p) for p in Path(d).glob('*.class')}
            rows[version]=actual
    assert compiled['2.5.0'] and compiled['2.7.5']
    return dict(upstream=PIN,source_sha256=SOURCE_SHA,account_sha256=ORIGINAL_SHA,
        selector_sha256=digest(HERE.parent/'quality/original_fixtures.cjs'),
        maven_artifacts=artifacts,modern_mybatis_sha256=MODERN_SHA,
        driver_sha256=digest(__file__),fixture_sha256={f:digest(HERE/f) for f in ('Account.java','LegacyProbe.java')},
        javac=subprocess.check_output(['javac','-version'],text=True).strip(),
        class_sha256=compiled,observations=rows,
        scope='Actual official parser/getSql of exact original Account XML with separately authored Java property stub; corrected modern DTD, source-order, namespace mode and malformed/competing controls. HTTPS Central artifact plus published independent SHA256/SHA512 match; detached signer not verified. No DB, JDBC/session, SQL execution or external DTD retrieval.')
if __name__=='__main__':
    up,sdk,modern,out=map(lambda x:Path(x).resolve(),sys.argv[1:])
    report=measure(up,sdk,modern)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print({v:len(rows)-1 for v,rows in report['observations'].items()})
