use crate::effect_catalog::Candidate;
use cmrt_patches::PluginTerm;
use cmrt_tui_core::text_filter;

pub(super) fn matching_candidates(
    candidates: &[Candidate],
    query: &str,
) -> Result<Vec<usize>, String> {
    let plugin_terms: Vec<_> = query
        .split_whitespace()
        .filter_map(PluginTerm::parse)
        .collect();
    let solos: Vec<_> = plugin_terms
        .iter()
        .filter_map(|term| match term {
            PluginTerm::Solo(name) => Some(cmrt_patches::plugin_slug(name)),
            PluginTerm::Mute(_) => None,
        })
        .collect();
    let mutes: Vec<_> = plugin_terms
        .iter()
        .filter_map(|term| match term {
            PluginTerm::Mute(name) => Some(cmrt_patches::plugin_slug(name)),
            PluginTerm::Solo(_) => None,
        })
        .collect();
    let text_query = query
        .split_whitespace()
        .filter(|term| PluginTerm::parse(term).is_none())
        .collect::<Vec<_>>()
        .join(" ");
    let condition = text_filter::compile_condition(&text_query)?;
    Ok(candidates
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            let plugin = cmrt_patches::plugin_slug(&candidate.plugin_name);
            if (solos.is_empty() || solos.iter().any(|solo| solo == &plugin))
                && !mutes.iter().any(|mute| mute == &plugin)
                && text_filter::matches_any_field(
                    &condition,
                    &[
                        &candidate.name,
                        &candidate.category,
                        &candidate.kind,
                        &candidate.plugin_name,
                    ],
                )
            {
                Some(index)
            } else {
                None
            }
        })
        .collect())
}
