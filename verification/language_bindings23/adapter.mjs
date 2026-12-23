export * from './member-source.mjs';
import {getSupportedLanguages} from './member-source.mjs';
// Lifecycle for the original Vitest suite afterEach, not the native answer.
// Codeweave has statically linked grammars and does not model this JS cache.
export {clearParserCache} from './src/extraction/grammars';
export function getParser(key){
 if(!getSupportedLanguages().includes(key))return null;
 throw Error('NativeOperationUnavailable: native parser instances do not cross this verification transport');
}
export function matchReference(){throw Error('NativeOperationUnavailable: injected JS name-matcher context is not an indexed repository');}
export {ReferenceResolver,createResolver,ResolutionContext,resolveMethodOnType,matchByQualifiedName,preferCallSiteFile,matchMethodCall,resolveImportPath,extractImportMappings,resolveJvmImport,loadCppIncludeDirs,clearCppIncludeDirCache,isPhpIncludePathRef,detectFrameworks,getAllFrameworkResolvers,QueryBuilder,DatabaseConnection} from './resolution-base.mjs';
