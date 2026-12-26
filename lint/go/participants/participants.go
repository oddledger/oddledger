// Package participants flags indexer code that builds a transaction's
// participant list from the envelope instead of the meta.
//
// The envelope names accounts that may not change (a payment to yourself)
// and leaves out accounts that do: the fee source of a fee bump, a
// sponsor, the offer owners a path payment fills against. The meta, the
// ledger entries the transaction actually changed, is the record to use.
//
// The check is syntactic and uses only the standard library. It reports an
// append to, or assignment of, a variable or field whose name contains
// "participant" when the value comes from an expression that reaches into an
// envelope: a selector named Envelope, a variable named env or envelope (any
// case), or a local variable that was itself read from one, such as the
// range variable in `for _, op := range tx.Envelope.Operations()`.
package participants

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"strings"
)

// Finding is one place the rule fired.
type Finding struct {
	Pos     token.Position
	Message string
}

func (f Finding) String() string {
	return fmt.Sprintf("%s: %s", f.Pos, f.Message)
}

// Message is the text every finding carries.
const Message = "participants taken from the transaction envelope; derive them from the meta (the ledger entries the transaction changed) instead"

// CheckFile parses one Go source file and returns its findings.
func CheckFile(fset *token.FileSet, filename string, src any) ([]Finding, error) {
	file, err := parser.ParseFile(fset, filename, src, parser.ParseComments)
	if err != nil {
		return nil, err
	}
	return Check(fset, file), nil
}

// Check returns the findings for a parsed file.
func Check(fset *token.FileSet, file *ast.File) []Finding {
	var out []Finding
	for _, decl := range file.Decls {
		fn, ok := decl.(*ast.FuncDecl)
		if !ok || fn.Body == nil {
			continue
		}
		out = append(out, checkFunc(fset, fn.Body)...)
	}
	return out
}

// tainted returns the local names in a function body that hold values read
// from an envelope: range variables over an envelope's parts, and variables
// defined from one. It repeats until nothing new is found, so a value passed
// through several variables is still followed.
func tainted(body *ast.BlockStmt) map[string]bool {
	t := map[string]bool{}
	for changed := true; changed; {
		changed = false
		mark := func(e ast.Expr) {
			if id, ok := e.(*ast.Ident); ok && id.Name != "_" && !t[id.Name] {
				t[id.Name] = true
				changed = true
			}
		}
		ast.Inspect(body, func(n ast.Node) bool {
			switch n := n.(type) {
			case *ast.RangeStmt:
				if readsEnvelope(n.X, t) {
					if n.Key != nil {
						mark(n.Key)
					}
					if n.Value != nil {
						mark(n.Value)
					}
				}
			case *ast.AssignStmt:
				for i, lhs := range n.Lhs {
					if namesParticipants(lhs) {
						continue
					}
					if rhs := pick(n.Rhs, i); rhs != nil && readsEnvelope(rhs, t) {
						mark(lhs)
					}
				}
			}
			return true
		})
	}
	return t
}

func checkFunc(fset *token.FileSet, body *ast.BlockStmt) []Finding {
	var out []Finding
	t := tainted(body)
	report := func(n ast.Node) {
		out = append(out, Finding{Pos: fset.Position(n.Pos()), Message: Message})
	}
	ast.Inspect(body, func(n ast.Node) bool {
		switch n := n.(type) {
		case *ast.AssignStmt:
			for i, lhs := range n.Lhs {
				if !namesParticipants(lhs) {
					continue
				}
				// participants = append(participants, x) is handled as a call below.
				rhs := pick(n.Rhs, i)
				if call, ok := rhs.(*ast.CallExpr); ok && isAppend(call) {
					continue
				}
				if rhs != nil && readsEnvelope(rhs, t) {
					report(n)
				}
			}
		case *ast.CallExpr:
			if isAppend(n) && len(n.Args) > 1 && namesParticipants(n.Args[0]) {
				for _, arg := range n.Args[1:] {
					if readsEnvelope(arg, t) {
						report(n)
						break
					}
				}
			}
		case *ast.CompositeLit:
			// []string{env.SourceAccount()...} assigned to a participants field.
			for _, elt := range n.Elts {
				kv, ok := elt.(*ast.KeyValueExpr)
				if ok && namesParticipants(kv.Key) && readsEnvelope(kv.Value, t) {
					report(kv)
				}
			}
		}
		return true
	})
	return out
}

func pick(exprs []ast.Expr, i int) ast.Expr {
	if len(exprs) == 1 {
		return exprs[0]
	}
	if i < len(exprs) {
		return exprs[i]
	}
	return nil
}

func isAppend(call *ast.CallExpr) bool {
	id, ok := call.Fun.(*ast.Ident)
	return ok && id.Name == "append"
}

// namesParticipants reports whether an expression is a variable, field or
// key whose name contains "participant".
func namesParticipants(e ast.Expr) bool {
	switch e := e.(type) {
	case *ast.Ident:
		return strings.Contains(strings.ToLower(e.Name), "participant")
	case *ast.SelectorExpr:
		return strings.Contains(strings.ToLower(e.Sel.Name), "participant")
	case *ast.IndexExpr:
		return namesParticipants(e.X)
	case *ast.StarExpr:
		return namesParticipants(e.X)
	}
	return false
}

// readsEnvelope reports whether an expression reaches into an envelope, or
// uses a local name that holds a value read from one.
func readsEnvelope(e ast.Expr, tainted map[string]bool) bool {
	found := false
	ast.Inspect(e, func(n ast.Node) bool {
		if found {
			return false
		}
		switch n := n.(type) {
		case *ast.SelectorExpr:
			if n.Sel.Name == "Envelope" {
				found = true
			}
		case *ast.Ident:
			name := strings.ToLower(n.Name)
			if name == "env" || name == "envelope" || strings.HasSuffix(name, "envelope") || tainted[n.Name] {
				found = true
			}
		}
		return true
	})
	return found
}
