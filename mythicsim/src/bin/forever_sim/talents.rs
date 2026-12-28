use super::{translate::key, Error};
use forever_engine::levelling::talent_layout;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Row {
    tree: String,
    talent: String,
    id: u32,
    ranks: u32,
}

#[derive(Deserialize)]
struct Tree {
    name: String,
    talents: Vec<Talent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Talent {
    id: u32,
    name: String,
    field_name: String,
    max_points: u32,
}

macro_rules! tree_data {
    ($class:literal) => {
        include_str!(concat!(
            "../../../../ui/core/talents/trees/",
            $class,
            ".json"
        ))
    };
}

pub(super) fn encode(class: &str, rows: &[Row]) -> Result<String, Error> {
    if rows.is_empty() {
        return Ok(String::new());
    }
    let data = match class {
        "ClassWarrior" => tree_data!("warrior"),
        "ClassPaladin" => tree_data!("paladin"),
        "ClassHunter" => tree_data!("hunter"),
        "ClassRogue" => tree_data!("rogue"),
        "ClassPriest" => tree_data!("priest"),
        "ClassShaman" => tree_data!("shaman"),
        "ClassMage" => tree_data!("mage"),
        "ClassWarlock" => tree_data!("warlock"),
        "ClassDruid" => tree_data!("druid"),
        _ => return Err(Error::new("class", format!("no talent data for {class}"))),
    };
    let data: Vec<Tree> =
        serde_json::from_str(data).map_err(|err| Error::new("talents", err.to_string()))?;
    let layout = talent_layout(class).ok_or_else(|| Error::new("class", "no talent layout"))?;
    let mut digits = layout.each_ref().map(|tree| vec![None; tree.len()]);
    for row in rows {
        let tree_name = key(&row.tree);
        let talent_name = key(&row.talent);
        let matched = data
            .iter()
            .enumerate()
            .flat_map(|(index, tree)| tree.talents.iter().map(move |talent| (index, tree, talent)))
            .find(|(_, tree, talent)| {
                (row.id != 0 && row.id == talent.id)
                    || (key(&tree.name) == tree_name && key(&talent.name) == talent_name)
            });
        let tree = matched
            .map(|(index, _, _)| index)
            .or_else(|| data.iter().position(|tree| key(&tree.name) == tree_name));
        let Some((tree, slot, max)) = tree.and_then(|tree| {
            layout
                .get(tree)?
                .iter()
                .enumerate()
                .find_map(|(slot, talent)| {
                    let data = matched.map(|(_, _, data)| data);
                    let same_talent = data.is_some_and(|data| {
                        key(&talent.field) == key(&data.field_name)
                            || key(talent.name) == key(&data.name)
                            || (talent.name.is_empty() && key(&talent.field) == key(&data.name))
                    }) || (!talent_name.is_empty()
                        && key(talent.name) == talent_name);
                    same_talent.then(|| {
                        (
                            tree,
                            slot,
                            talent
                                .max_ranks
                                .unwrap_or_else(|| data.map_or(0, |data| data.max_points)),
                        )
                    })
                })
        }) else {
            return Err(Error::new(
                "talents",
                format!(
                    "unknown {class} talent {} / {} ({})",
                    row.tree, row.talent, row.id
                ),
            ));
        };
        if row.ranks > max || row.ranks > 9 {
            return Err(Error::new(
                "talents",
                format!("{} has {} ranks, maximum is {max}", row.talent, row.ranks),
            ));
        }
        if digits[tree][slot].replace(row.ranks).is_some() {
            return Err(Error::new(
                "talents",
                format!("duplicate talent {}", row.talent),
            ));
        }
    }
    Ok(digits
        .map(|ranks| {
            ranks
                .into_iter()
                .map(|rank| char::from_digit(rank.unwrap_or(0), 10).unwrap())
                .collect::<String>()
                .trim_end_matches('0')
                .to_owned()
        })
        .join("-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uses_forever_positions_by_name_or_id() {
        let rows: Vec<Row> = serde_json::from_value(json!([
            {"tree": "Frost", "talent": "Precision", "id": 0, "ranks": 3}
        ]))
        .unwrap();
        assert_eq!(encode("ClassMage", &rows).unwrap(), "--003");
        let rows: Vec<Row> = serde_json::from_value(json!([
            {"tree": "", "talent": "", "id": 105924, "ranks": 5}
        ]))
        .unwrap();
        assert_eq!(encode("ClassWarlock", &rows).unwrap(), "005--");
    }

    #[test]
    fn rejects_unknown_talents_and_invalid_ranks() {
        for (talent, ranks) in [("Not a talent", 1), ("Precision", 4)] {
            let rows: Vec<Row> = serde_json::from_value(json!([
                {"tree": "Frost", "talent": talent, "id": 0, "ranks": ranks}
            ]))
            .unwrap();
            assert_eq!(encode("ClassMage", &rows).unwrap_err().code, "talents");
        }
        assert_eq!(encode("ClassMage", &[]).unwrap(), "");
    }
}
