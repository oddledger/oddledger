package participants

import "fmt"

func fmtSscanf(line string, want *int) (int, error) {
	return fmt.Sscanf(line, "// want: %d", want)
}
