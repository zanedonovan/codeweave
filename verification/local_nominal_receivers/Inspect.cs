// Verification only: query the real Roslyn binder. Never load or execute subject code.
using System; using System.IO; using System.Linq; using System.Text.Json;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax;
class Inspect {
 static void Main(string[] a) {
  var t=CSharpSyntaxTree.ParseText(File.ReadAllText(a[1]),new CSharpParseOptions(LanguageVersion.CSharp12));
  var refs=Directory.GetFiles(a[0],"*.dll").Select(p=>MetadataReference.CreateFromFile(p));
  var c=CSharpCompilation.Create("Subject",new[]{t},refs,new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary));var m=c.GetSemanticModel(t);
  using var output=new MemoryStream();var emitted=c.Emit(output);
  var calls=t.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>().Select(n=>{
   var info=m.GetSymbolInfo(n);var method=info.Symbol as IMethodSymbol;
   var pos=n.GetLocation().GetLineSpan().StartLinePosition;
   return new{symbol=method==null?null:method.ContainingType.Name+"::"+method.Name,line=pos.Line+1,col=pos.Character,reason=info.CandidateReason.ToString()};
  });
  Console.Write(JsonSerializer.Serialize(new{emitted=emitted.Success,diagnostics=emitted.Diagnostics.Where(d=>d.Severity==DiagnosticSeverity.Error).Select(d=>d.Id),calls}));
 }
}
