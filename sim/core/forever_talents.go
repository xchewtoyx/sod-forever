package core

import (
	"fmt"
	"slices"
	"strings"

	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/ui/core/talents/trees"
	"google.golang.org/protobuf/reflect/protoreflect"
)

// Wire numbers survive moves and deletions. They are not picker offsets.
func FillTalentsProto(data protoreflect.Message, value string) {
	class := strings.TrimSuffix(string(data.Descriptor().Name()), "Talents")
	fields := data.Descriptor().Fields()
	err := trees.ForClass(class).Walk(value, func(t trees.Talent, rank int) {
		field := fields.ByJSONName(t.FieldName)
		if field.Kind() == protoreflect.BoolKind {
			data.Set(field, protoreflect.ValueOfBool(true))
		} else {
			data.Set(field, protoreflect.ValueOfInt32(int32(rank)))
		}
	})
	if err != nil {
		panic(err)
	}
}

func validateTalents(request *proto.RaidSimRequest) ([]string, error) {
	var missing []string
	for _, party := range request.GetRaid().GetParties() {
		for _, player := range party.GetPlayers() {
			class := strings.TrimPrefix(player.GetClass().String(), "Class")
			if player.GetTalentsString() == "" {
				continue
			}
			msg := player.ProtoReflect()
			if spec := msg.WhichOneof(msg.Descriptor().Oneofs().ByName("spec")); spec != nil && !strings.HasSuffix(string(spec.Message().Name()), class) {
				return nil, fmt.Errorf("%s talents do not match spec %s", class, spec.Name())
			}
			err := trees.ForClass(class).Walk(player.GetTalentsString(), func(t trees.Talent, _ int) {
				if t.Status == "not modelled" && !slices.Contains(missing, t.Name) {
					missing = append(missing, t.Name)
				}
			})
			if err != nil {
				return nil, fmt.Errorf("%s: %w", class, err)
			}
		}
	}
	if len(missing) > 0 && !request.AllowUnmodelled {
		return nil, fmt.Errorf("unmodelled talents: %s (set allowUnmodelled to true to run anyway)", strings.Join(missing, ", "))
	}
	return missing, nil
}
