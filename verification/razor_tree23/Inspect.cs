// Read compiler-emitted metadata only; never load/run the fixture assembly.
using System;
using System.IO;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;
using System.Linq;
using System.Text.Json;

using var f=File.OpenRead(args[0]); using var pe=new PEReader(f); var r=pe.GetMetadataReader();
foreach(var handle in r.TypeDefinitions){
    var t=r.GetTypeDefinition(handle);
    if(r.GetString(t.Name)!="List") continue;
    foreach(var fieldHandle in t.GetFields()){
        var field=r.GetFieldDefinition(fieldHandle);
        if(r.GetString(field.Name)!="_b")continue;
        var signature=r.GetBlobReader(field.Signature);
        if(signature.ReadByte()!=6||signature.ReadByte()!=18)throw new Exception("expected class field signature");
        int token=signature.ReadCompressedInteger(); if((token&3)!=0)throw new Exception("expected source TypeDef");
        var target =r.GetTypeDefinition(MetadataTokens.TypeDefinitionHandle(token>>2));
        if(!target.GetDeclaringType().IsNil)throw new Exception("non-top-level target");
        Console.WriteLine(JsonSerializer.Serialize(new{page=r.GetString(t.Namespace)+".List",field="_b",target=r.GetString(target.Namespace)+"."+r.GetString(target.Name)}));
    }
}
