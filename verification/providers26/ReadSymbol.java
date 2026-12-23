import java.nio.file.Path;
import java.util.*;
import javax.tools.*;
import javax.lang.model.element.*;
import com.sun.source.tree.*;
import com.sun.source.util.*;

public final class ReadSymbol {
    public static void main(String[] args) throws Exception {
        var compiler=ToolProvider.getSystemJavaCompiler();
        var diagnostics=new DiagnosticCollector<JavaFileObject>();
        try(var manager=compiler.getStandardFileManager(diagnostics,null,null)){
            var input=Arrays.stream(args).map(Path::of).toList();
            var task=(JavacTask)compiler.getTask(null,manager,diagnostics,List.of("-proc:none"),null,manager.getJavaFileObjectsFromPaths(input));
            var parsed=task.parse();
            task.analyze();
            var errors=diagnostics.getDiagnostics().stream().filter(d->d.getKind()==Diagnostic.Kind.ERROR).toList();
            if(!errors.isEmpty()){for(var d:errors)System.err.println(d.getCode());System.exit(1);}
            var trees=Trees.instance(task);
            new TreePathScanner<Void,Void>(){
                public Void visitMemberSelect(MemberSelectTree n,Void p){
                    var e=trees.getElement(getCurrentPath());
                    if(e!=null&&e.getKind()==ElementKind.FIELD)
                        System.out.println(e.getEnclosingElement()+"."+e.getSimpleName()+":"+e.getModifiers().contains(Modifier.STATIC));
                    return super.visitMemberSelect(n,p);
                }
            }.scan(parsed,null);
        }
    }
}
