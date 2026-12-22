// Trusted observer; parsed input is type-checked but never executed.
package main

import (
	"encoding/json"
	"flag"
	"go/ast"
	"go/importer"
	"go/parser"
	"go/token"
	"go/types"
	"os"
	"sort"
)

type Hit struct {
	Caller, Name, Receiver, Package string
	Line, Column, DeclaredLine      int
}

func main() {
	flag.Parse()
	fs := token.NewFileSet()
	var files []*ast.File
	for _, p := range flag.Args() {
		f, e := parser.ParseFile(fs, p, nil, 0)
		if e != nil {
			panic(e)
		}
		files = append(files, f)
	}
	errs := []string{}
	cfg := types.Config{Importer: importer.Default(), Error: func(e error) { errs = append(errs, e.Error()) }}
	info := types.Info{Selections: map[*ast.SelectorExpr]*types.Selection{}}
	_, _ = cfg.Check("example.local/subject", fs, files, &info)
	out := []Hit{}
	for _, f := range files {
		for _, d := range f.Decls {
			fun, ok := d.(*ast.FuncDecl)
			if !ok {
				continue
			}
			ast.Inspect(fun.Body, func(n ast.Node) bool {
				c, ok := n.(*ast.CallExpr)
				if !ok {
					return true
				}
				sel, ok := c.Fun.(*ast.SelectorExpr)
				if !ok {
					return true
				}
				s := info.Selections[sel]
				if s == nil {
					return true
				}
				m, ok := s.Obj().(*types.Func)
				if !ok {
					return true
				}
				sig := m.Type().(*types.Signature)
				t := sig.Recv().Type()
				if p, ok := t.(*types.Pointer); ok {
					t = p.Elem()
				}
				tname := types.TypeString(t, func(p *types.Package) string { return "" })
				pos := fs.Position(c.Pos())
				out = append(out, Hit{fun.Name.Name, m.Name(), tname, m.Pkg().Path(), pos.Line, pos.Column - 1, fs.Position(m.Pos()).Line})
				return true
			})
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Line < out[j].Line })
	if err := json.NewEncoder(os.Stdout).Encode(map[string]any{"errors": errs, "calls": out}); err != nil {
		panic(err)
	}
}
