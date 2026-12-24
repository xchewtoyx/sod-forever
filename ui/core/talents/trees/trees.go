// Package trees embeds the same generated layouts used by the talent picker.
package trees

import (
	"embed"
	"encoding/json"
	"fmt"
	"strings"
)

//go:embed *.json
var files embed.FS

type Talent struct {
	ID                      int
	Name, FieldName, Status string
	MaxPoints               int
}

type Tree struct {
	Name    string
	Talents []Talent
}

type Layout []Tree

var layouts = map[string]Layout{}

func init() {
	entries, err := files.ReadDir(".")
	if err != nil {
		panic(err)
	}
	for _, entry := range entries {
		data, err := files.ReadFile(entry.Name())
		if err != nil {
			panic(err)
		}
		var layout Layout
		if err := json.Unmarshal(data, &layout); err != nil {
			panic(err)
		}
		layouts[strings.TrimSuffix(entry.Name(), ".json")] = layout
	}
}

func ForClass(class string) Layout { return layouts[strings.ToLower(class)] }

// Walk visits allocated points in picker order. Tree strings omit trailing zeros.
func (layout Layout) Walk(value string, visit func(Talent, int)) error {
	if value == "" {
		return nil
	}
	parts := strings.Split(value, "-")
	if len(parts) > len(layout) {
		return fmt.Errorf("unknown class or too many talent trees")
	}
	for i, part := range parts {
		tree := layout[i]
		if len(part) > len(tree.Talents) {
			return fmt.Errorf("too many talents in %s", tree.Name)
		}
		for j, digit := range part {
			t := tree.Talents[j]
			rank := int(digit - '0')
			if rank < 0 || rank > t.MaxPoints {
				return fmt.Errorf("invalid rank %c for %s (max %d)", digit, t.Name, t.MaxPoints)
			}
			if rank > 0 {
				visit(t, rank)
			}
		}
	}
	return nil
}
