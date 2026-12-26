package participants

import (
	"go/token"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Each testdata file says how many findings it should produce in a
// "// want: N" comment on its first line.
func TestTestdata(t *testing.T) {
	files, err := filepath.Glob("testdata/*.go.txt")
	if err != nil {
		t.Fatal(err)
	}
	if len(files) < 6 {
		t.Fatalf("expected at least 6 testdata files, found %d", len(files))
	}
	for _, path := range files {
		src, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		first := strings.SplitN(string(src), "\n", 2)[0]
		var want int
		if _, err := fmtSscanf(first, &want); err != nil {
			t.Fatalf("%s: first line must be \"// want: N\": %v", path, err)
		}
		got, err := CheckFile(token.NewFileSet(), path, src)
		if err != nil {
			t.Fatalf("%s: %v", path, err)
		}
		if len(got) != want {
			t.Errorf("%s: want %d findings, got %d: %v", path, want, len(got), got)
		}
	}
}
