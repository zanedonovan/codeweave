// Verification helper only. Parse and bind source with Roslyn, emit to memory, never execute it.
using System;
using System.IO;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

static class Inspect {
    static IEnumerable<(string owner,TypeSyntax ty)> Slots(SyntaxTree tree){
        foreach(var n in tree.GetRoot().DescendantNodes()){
            switch(n){
                case MethodDeclarationSyntax m:
                    yield return (m.Identifier.ValueText,m.ReturnType);
                    foreach(var p in m.ParameterList.Parameters)if(p.Type!=null)yield return (m.Identifier.ValueText,p.Type);
                    break;
                case PropertyDeclarationSyntax p: yield return (p.Identifier.ValueText,p.Type); break;
                case FieldDeclarationSyntax f: foreach(var d in f.Declaration.Variables)yield return (d.Identifier.ValueText,f.Declaration.Type); break;
                case TypeDeclarationSyntax d when d.ParameterList!=null:
                    foreach(var p in d.ParameterList.Parameters)if(p.Type!=null)yield return (d.Identifier.ValueText,p.Type);
                    break;
            }
        }
    }
    public static void Main(string[] args){
        var refs=Directory.GetFiles(args[0],"*.dll").Select(f=>MetadataReference.CreateFromFile(f));
        var trees=Directory.GetFiles(args[1],"*.cs",SearchOption.AllDirectories)
            .Select(f=>CSharpSyntaxTree.ParseText(File.ReadAllText(f), new CSharpParseOptions(LanguageVersion.CSharp12),Path.GetRelativePath(args[1],f))).ToArray();
        var c=CSharpCompilation.Create("SlotProbeFixture",trees,refs,new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary));
        var report=new List<object>();
        foreach(var tree in trees){
            var model=c.GetSemanticModel(tree);
            foreach(var (owner,ty) in Slots(tree)){
                foreach(var name in ty.DescendantNodesAndSelf().OfType<SimpleNameSyntax>()){
                    var info=model.GetSymbolInfo(name);
                    if(info.Symbol is not ITypeSymbol type)continue;
                    var orig=type.OriginalDefinition;
                    var locations=orig.Locations.Where(l=>l.IsInSource).ToArray();
                    var at=tree.GetLineSpan(name.Identifier.Span).StartLinePosition;
                    foreach(var loc in locations){
                        report.Add(new { source=tree.FilePath,owner,line=at.Line+1,column=at.Character,target=loc.SourceTree.FilePath,
                            name=type.Name,fq=orig.ToDisplayString(SymbolDisplayFormat.CSharpErrorMessageFormat),arity=type is INamedTypeSymbol nt?nt.Arity:0,
                            kind=type.TypeKind.ToString(),assembly=orig.ContainingAssembly?.Name });
                    }
                }
            }
        }
        using var output=new MemoryStream();
        var emitted=c.Emit(output);
        Console.WriteLine(JsonSerializer.Serialize(new{emitted=emitted.Success,
            diagnostics=emitted.Diagnostics.Where(d=>d.Severity==DiagnosticSeverity.Error).Select(d=>d.Id).OrderBy(x=>x).ToArray(),slots=report}));
    }
}
