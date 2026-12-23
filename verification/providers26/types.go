// Observe real go/types on the selected inert source, not a loaded program.
package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"go/types"
	"os"
)

func main() {
	fset := token.NewFileSet()
	var files []*ast.File
	for _, p := range os.Args[1:] {
		f, e := parser.ParseFile(fset, p, nil, 0)
		if e != nil {
			panic(e)
		}
		files = append(files, f)
	}
	info := &types.Info{Defs: map[*ast.Ident]types.Object{}, Uses: map[*ast.Ident]types.Object{}, Types: map[ast.Expr]types.TypeAndValue{}}
	pkg, e := (&types.Config{}).Check("example.com/proj/codec", fset, files, info)
	if e != nil {
		fmt.Fprintln(os.Stderr, e)
		os.Exit(1)
	}
	for _, f := range files {
		ast.Inspect(f, func(n ast.Node) bool {
			a, ok := n.(*ast.AssignStmt)
			if !ok || len(a.Lhs) != 1 || len(a.Rhs) != 1 {
				return true
			}
			l, ok := a.Lhs[0].(*ast.Ident)
			if !ok {
				return true
			}
			v, ok := info.Uses[l].(*types.Var)
			if !ok || pkg.Scope().Lookup(v.Name()) != v {
				return true
			}
			i, ok := v.Type().Underlying().(*types.Interface)
			if !ok {
				return true
			}
			rhs := info.TypeOf(a.Rhs[0])
			fmt.Printf("%s %s %s %t\n", v.Name(), v.Type(), rhs, types.Implements(rhs, i))
			return true
		})
	}
}
