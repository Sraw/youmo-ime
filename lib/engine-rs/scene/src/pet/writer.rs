//! Kotlin `PetWriter`: a theme's pet back into its `<pet>` element.
use super::Pet;
use crate::theme::writer::number;

fn dp(v: f64) -> String {
    if v == 0.0 { "0".into() } else { format!("{}dp", number(v)) }
}

pub fn write(pet: &Pet) -> String {
    let mut out = format!("  <pet place=\"{}\" size=\"{}\"", pet.place.id(), dp(pet.size_dp));
    if pet.place != super::Place::BarEnd {
        out += &format!(
            " align=\"{}\" offset-x=\"{}\" offset-y=\"{}\"",
            pet.align.id(),
            dp(pet.offset_x_dp),
            dp(pet.offset_y_dp)
        );
    }
    out += ">\n";
    let mut states: Vec<_> = pet.states.iter().collect();
    states.sort_by_key(|(n, _)| *n);
    for (name, s) in states {
        out += &format!(
            "    <state name=\"{}\" sheet=\"{}\" frames=\"{}\" columns=\"{}\" fps=\"{}\" loop=\"{}\"/>\n",
            name.id(),
            s.sheet.replace('&', "&amp;"),
            s.frames,
            s.columns,
            s.fps,
            s.looped
        );
    }
    out + "  </pet>\n"
}
