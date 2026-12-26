// Command oddledger-lint runs Oddledger's ingestion checks over Go files.
//
//	oddledger-lint ./path/to/indexer/...
//
// It exits 1 when it finds something and 2 when it can't read a file.
package main

import (
	"fmt"
	"go/token"
	"io/fs"
	"os"
	"path/filepath"
	"strings"

	"github.com/oddledger/oddledger/lint/go/participants"
)

func main() {
	if len(os.Args) < 2 {
		fmt.Fprintln(os.Stderr, "usage: oddledger-lint <dir or file>...")
		os.Exit(2)
	}
	fset := token.NewFileSet()
	findings, failed := 0, false
	for _, arg := range os.Args[1:] {
		root := strings.TrimSuffix(arg, "/...")
		err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if d.IsDir() {
				if name := d.Name(); path != root && (name == "vendor" || name == "testdata" || strings.HasPrefix(name, ".")) {
					return filepath.SkipDir
				}
				return nil
			}
			if !strings.HasSuffix(path, ".go") {
				return nil
			}
			got, err := participants.CheckFile(fset, path, nil)
			if err != nil {
				fmt.Fprintln(os.Stderr, err)
				failed = true
				return nil
			}
			for _, f := range got {
				fmt.Println(f)
			}
			findings += len(got)
			return nil
		})
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			failed = true
		}
	}
	switch {
	case failed:
		os.Exit(2)
	case findings > 0:
		os.Exit(1)
	}
}
