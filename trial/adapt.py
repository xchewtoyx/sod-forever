"""Run from a clean copy of WoWSims Forever 415a7577 with ../base at 0a90ad9."""
from pathlib import Path
def edit(path, old, new):
    p=Path(path)
    body=p.read_text()
    assert old in body, path
    p.write_text(body.replace(old,new))
cli='cmd/wowsimcli/cmd/sim_request.go'
edit(cli,'import (','''import (
    "encoding/json"
    "github.com/wowsims/forever/sim/core/spelldata"''')
edit(cli,'return request, nil, nil','''// Disposable, one JSON request per process. Only direct cast rows are checked.
        var extra struct { Raid struct { Parties []struct { Players []struct { Level int32 } } } }
        if err := json.Unmarshal(data, &extra); err != nil {return nil,nil,err}
        if len(extra.Raid.Parties)!=1 || len(extra.Raid.Parties[0].Players)!=1 {
            return nil,nil,fmt.Errorf("trial needs one player")
        }
        lv := extra.Raid.Parties[0].Players[0].Level
        if lv!=0 {
            if lv<10 || lv>60 {return nil,nil,fmt.Errorf("trial level outside 10..60")}
            core.TrialLevel=lv
        }
        if core.TrialLevel<60 {
            for _,row:=range request.Raid.Parties[0].Players[0].GetRotation().GetPriorityList(){
                id:=row.GetAction().GetCastSpell().GetSpellId().GetSpellId()
                if id==0 {continue}
                s:=spelldata.Find(id)
                if s==spelldata.Nil || s.NoSpellLevels || int32(s.SpellLevel)>core.TrialLevel {
                    return nil,nil,fmt.Errorf("spell %d unavailable at %d (level %d)",id,core.TrialLevel,s.SpellLevel)
                }
            }
        }
        return request, nil, nil''')
edit('sim/core/character.go','Level:       CharacterLevel,','Level:       TrialLevel,')
edit('sim/core/character.go','character.AddStats(character.baseStats)','''if TrialLevel<60 {
        table:=classicLevels[character.Class]
        i:=TrialLevel-10
        b:=&character.baseStats
        b[stats.Strength], b[stats.Agility], b[stats.Stamina]=table.strength[i], table.agility[i], table.stamina[i]
        b[stats.Intellect], b[stats.Spirit]=table.intellect[i],table.spirit[i]
        b[stats.Health], b[stats.Mana]=table.health[i],table.mana[i]
    }
    character.AddStats(character.baseStats)''')
table=Path('../base/sim/core/level_stats.go').read_text().split('func init()')[0]
Path('sim/core/trial.go').write_text(table.replace('wowsims/sod','wowsims/forever').replace('"github.com/wowsims/forever/sim/core/stats"','')+'var TrialLevel int32 = CharacterLevel\n')
edit('sim/core/spelldata/effect.go','core.CharacterLevel','core.TrialLevel')
edit('sim/mage/mage.go','raidBuffs.ArcaneIntellect = true','raidBuffs.ArcaneIntellect = core.TrialLevel == 60')
