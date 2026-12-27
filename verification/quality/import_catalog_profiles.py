"""Original literal import-catalog declarations; separate held indexer SDK."""
NAME='explicit-import-catalog'
CPP_NAME='explicit-cpp-include-catalog'
CPP_LINES=[2871,2893,2916,2938,2961,3005,3029,3052]
SOURCE='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
LINES=[534,556,578,597,645,653,660,667,677,690,695,701,707,721]
SCOPE='candidate-import-catalog-probe explicit in-memory import catalog (not packaged CLI, route or compiler)'
ALIASES=('../src/types','../src/resolution/name-matcher','../src/resolution/import-resolver',
         '../src/resolution/frameworks','../src/resolution/types','../src/resolution',
         '../src/db/queries','../src/db','../src')
def profiles():
    if LINES!=sorted(set(LINES)) or len(LINES)!=14:raise ValueError('changed original import catalog census')
    if CPP_LINES!=sorted(set(CPP_LINES)) or len(CPP_LINES)!=8 or set(LINES)&set(CPP_LINES):raise ValueError('changed original C/C++ include census')
    return {NAME:dict(subject='import-catalog-probe',runner='quality/import_catalog_runner.py',
        selector='quality/phase16_sites.cjs',sources={'resolution':SOURCE},
        manifest='d8e191a9414f6e1d39334b706a729f2cde266fd46d31575854aee8cd3f9f4b63',
        count=14,declarations=14,sites={'resolution':LINES},aliases=ALIASES,
        drivers=['quality/import_catalog_profiles.py','quality/import_catalog_audit.cjs',
                 'quality/import_catalog_adapter.mjs','quality/import_catalog_probe.py','quality/library_probe.py'],
        copies={'adapter.mjs':'quality/import_catalog_adapter.mjs'}),
        CPP_NAME:dict(subject='import-catalog-probe',runner='quality/import_catalog_runner.py',
        selector='quality/phase16_sites.cjs',sources={'resolution':SOURCE},
        manifest='e815f435cdb27dcf1acd6cb806afae9585e57215f8289a20d63c41797e8b7104',
        count=8,declarations=8,sites={'resolution':CPP_LINES},aliases=ALIASES,
        audit='cpp_import_catalog_audit.cjs',
        drivers=['quality/import_catalog_profiles.py','quality/cpp_import_catalog_audit.cjs',
                 'quality/cpp_import_catalog_adapter.mjs','quality/import_catalog_probe.py','quality/library_probe.py'],
        copies={'adapter.mjs':'quality/cpp_import_catalog_adapter.mjs'})}
