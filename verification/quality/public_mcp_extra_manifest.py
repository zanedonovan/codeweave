"""Reviewed exact fixture bytes, config, requests and finite loop bounds."""
import hashlib,json
LOOKUP='symbol-lookup.test.ts'
ADAPTIVE='adaptive-explore-sizing.test.ts'
REQUESTS={('symbol-lookup.test.ts', 109): {'symbol': 'stage_apply::run', 'includeCode': False},
 ('symbol-lookup.test.ts', 117): {'symbol': 'stage_apply::run', 'includeCode': False},
 ('symbol-lookup.test.ts', 126): {'symbol': 'configurator::stage_apply::run', 'includeCode': False},
 ('symbol-lookup.test.ts', 133): {'symbol': 'crate::configurator::stage_apply::run', 'includeCode': False},
 ('symbol-lookup.test.ts', 139): {'symbol': 'configurator/stage_apply/run', 'includeCode': False},
 ('symbol-lookup.test.ts', 145): {'symbol': 'run', 'includeCode': False},
 ('symbol-lookup.test.ts', 152): {'symbol': 'run', 'includeCode': False},
 ('symbol-lookup.test.ts', 161): {'symbol': 'stage_apply::nonexistent_fn', 'includeCode': False},
 ('symbol-lookup.test.ts', 166): {'symbol': 'run', 'includeCode': True, 'file': 'stage_detect.rs'},
 ('symbol-lookup.test.ts', 211): {'symbol': 'Session.request', 'includeCode': False},
 ('symbol-lookup.test.ts', 218): {'symbol': 'request', 'includeCode': True},
 ('adaptive-explore-sizing.test.ts', 291): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter',
                                            'maxFiles': 12},
 ('adaptive-explore-sizing.test.ts', 312): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter',
                                            'maxFiles': 12},
 ('adaptive-explore-sizing.test.ts', 323): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter',
                                            'maxFiles': 12},
 ('adaptive-explore-sizing.test.ts', 333): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter',
                                            'maxFiles': 12},
 ('adaptive-explore-sizing.test.ts', 354): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter authenticate encode AuthInterceptor Codec '
                                                     'JsonCodec',
                                            'maxFiles': 15},
 ('adaptive-explore-sizing.test.ts', 372): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter authenticate encode AuthInterceptor Codec '
                                                     'JsonCodec',
                                            'maxFiles': 15},
 ('adaptive-explore-sizing.test.ts', 390): {'query': 'dispatch proceed handleLogging LoggingInterceptor '
                                                     'BridgeInterceptor CacheInterceptor RetryInterceptor '
                                                     'ResponseFormatter intercept',
                                            'maxFiles': 12}}
EXPANDED={(LOOKUP,145):3,(ADAPTIVE,291):13}
RUST={'Cargo.toml': '73ddf4761c87dd07e97ccb99b2e282fff31612e9e86aefe6a2f20deb0cc55af8',
 'src/configurator/mod.rs': '36b324159801331a9e77795821cdeb6656a3e019c529d77670604bbe1ba26f3b',
 'src/configurator/stage_apply.rs': '3685442db494a2b42421ca3460da4572dfe71d84e68c642253cb32bad39c2189',
 'src/configurator/stage_detect.rs': '8ce960b152422176ace3400ad9aadebd835a964c577ed1f0ba427e0f8ef260e1',
 'src/lib.rs': '94911536ba305841d581d4556be30c91656d292a7c6348a3cfff98a0a5530c97',
 'src/scheduler.rs': '9266b854f74543517450604636a0d5bd5d02cea2bc170709a1b650745025c192'}
TS={'src/session.ts': '4a64f494ff0d49dc370dbb052a53538c247b802f844087a7285b6c9c2ac2ec21'}
ADAPTIVE_FILES={'src/auth-interceptor.ts': '2e44c901c227c6dec7fda5fc2cfbb4d1a5569c3be763338e652f29bd0d8fad3f',
 'src/bridge-interceptor.ts': '9d6424394040f43a986fd2bb9afbb0c166fca610b441184942ba1dee16340e7d',
 'src/cache-interceptor.ts': 'cef8d1dd5526476f43e53b9a0c58f2fba105305a04dae1c874c7fc6b49c2a8be',
 'src/codec.ts': '65e54a98003afdc4beb3ac79193966c487f89306db1f94eb47a43460cc337088',
 'src/dispatcher.ts': 'b469888b2664f52843b6e6f7f3d602a57f8037fee0594ecca660409ca7837cf3',
 'src/formatter.ts': 'fd35f1b55f7dd5eeb89cf9ec8073edd617e6948725633afba064d41a622b806f',
 'src/interceptor.ts': 'dbebaee1d8247410470f36f508287e7d4df1023f0ace16c18618e7034fd418ed',
 'src/logging-interceptor.ts': 'f91f19a3e94256da39df65796d24517d7a104ad9fbbbef09a8ddedd6e17de2c2',
 'src/response-formatter.ts': '527ac0da1bef41e653392fc62fb9799c20f34c312b0734f8481639b354a93216',
 'src/retry-interceptor.ts': 'bdca3a6715609c19625c45f9b2d23377f3ae92eaad360f0c702cec100446e723'}
def fixture(key):
    file,line=key
    if key not in REQUESTS:raise ValueError('unknown extra public fixture')
    files,include=(ADAPTIVE_FILES,'**/*.ts') if file==ADAPTIVE else (TS,'src/**/*.ts') if line>=211 else (RUST,'**/*.rs')
    policy={'include':[include],'exclude':[]}
    digest=hashlib.sha256(json.dumps(policy,separators=(',',':')).encode()).hexdigest()
    full={**files,'spannercg.json':digest}
    admitted={name:value for name,value in files.items() if name.endswith(('.rs','.ts'))}
    return policy,full,admitted
