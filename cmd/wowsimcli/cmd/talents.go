package cmd

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strings"

	"github.com/spf13/cobra"
	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/ui/core/talents/trees"
)

// A valid string can mean different talents in SoD and Forever. Show the
// interpretation on stderr without changing machine-readable results.
func reportTalentOrder(w io.Writer, raid *proto.Raid) {
	for _, party := range raid.GetParties() {
		for _, player := range party.GetPlayers() {
			class := strings.TrimPrefix(player.GetClass().String(), "Class")
			value := player.GetTalentsString()
			var points []string
			err := trees.ForClass(class).Walk(value, func(t trees.Talent, rank int) {
				points = append(points, fmt.Sprintf("%s %d", t.Name, rank))
			})
			if err == nil && len(points) > 0 {
				fmt.Fprintf(w, "Forever %s %q = %s. Rebuild SoD strings by talent ID or name.\n", class, value, strings.Join(points, ", "))
			}
		}
	}
}

type targetTalent struct {
	Talent    string
	ID, Ranks int
}

type convertedSlot struct {
	Slot          string   `json:"slot"`
	TalentsString string   `json:"talentsString"`
	Unmodelled    []string `json:"unmodelledTalents"`
}

func convertSlot(layout trees.Layout, slot string, rows []targetTalent) (convertedSlot, error) {
	out := convertedSlot{Slot: slot, Unmodelled: []string{}}
	points := make(map[int]int)
	for _, row := range rows {
		var byID, byName trees.Talent
		for _, tree := range layout {
			for _, t := range tree.Talents {
				if t.ID == row.ID {
					byID = t
				}
				if strings.EqualFold(t.Name, row.Talent) {
					byName = t
				}
			}
		}
		t := byID
		if t.ID == 0 {
			t = byName
		}
		if t.ID == 0 {
			return out, fmt.Errorf("unknown talent %q (id %d)", row.Talent, row.ID)
		}
		if _, ok := points[t.ID]; ok {
			return out, fmt.Errorf("duplicate talent %s", t.Name)
		}
		if row.Ranks < 0 || row.Ranks > t.MaxPoints {
			return out, fmt.Errorf("invalid rank %d for %s", row.Ranks, t.Name)
		}
		points[t.ID] = row.Ranks
	}
	var parts []string
	for _, tree := range layout {
		var ranks strings.Builder
		for _, t := range tree.Talents {
			ranks.WriteByte('0' + byte(points[t.ID]))
			if points[t.ID] > 0 && t.Status == "not modelled" {
				out.Unmodelled = append(out.Unmodelled, t.Name)
			}
		}
		parts = append(parts, strings.TrimRight(ranks.String(), "0"))
	}
	out.TalentsString = strings.TrimRight(strings.Join(parts, "-"), "-")
	return out, nil
}

func convertTargets(r io.Reader, w io.Writer) error {
	var input struct {
		Class string
		Slots []struct {
			Slot   string
			Target []targetTalent
		}
	}
	if err := json.NewDecoder(r).Decode(&input); err != nil {
		return err
	}
	layout := trees.ForClass(input.Class)
	if len(layout) == 0 || len(input.Slots) == 0 {
		return fmt.Errorf("expected a known class and at least one slot")
	}
	var output []convertedSlot
	for _, slot := range input.Slots {
		if slot.Target == nil {
			return fmt.Errorf("missing target for slot %s", slot.Slot)
		}
		out, err := convertSlot(layout, slot.Slot, slot.Target)
		if err != nil {
			return fmt.Errorf("slot %s: %w", slot.Slot, err)
		}
		output = append(output, out)
	}
	return json.NewEncoder(w).Encode(output)
}

var talentsCmd = &cobra.Command{
	Use:   "talents [target.json]",
	Short: "Convert target slots to Forever talent strings (defaults to stdin)",
	Args:  cobra.MaximumNArgs(1),
	RunE: func(cmd *cobra.Command, args []string) error {
		if len(args) == 0 {
			return convertTargets(cmd.InOrStdin(), cmd.OutOrStdout())
		}
		file, err := os.Open(args[0])
		if err != nil {
			return err
		}
		defer file.Close()
		return convertTargets(file, cmd.OutOrStdout())
	},
}
