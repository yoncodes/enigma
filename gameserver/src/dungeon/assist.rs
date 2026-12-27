use super::*;
use crate::logic::{profile::ProfileManager, social::SocialManager};

pub async fn refresh_assist(
    db: &SqlitePool,
    player_id: i64,
    request: RefreshAssistRequest,
) -> Result<RefreshAssistReply, AppError> {
    let ext_trimmed = request.ext.as_deref().unwrap_or_default().trim();
    let mut careers = BTreeMap::<i32, Vec<AssistHeroInfo>>::new();
    let candidates = SocialManager::new(player_id)
        .assist_candidates(db, 20)
        .await?;

    if ext_trimmed.is_empty() {
        for (candidate_id, is_friend) in candidates {
            for (career, assist) in ProfileManager::new(candidate_id)
                .assist_roster(db, is_friend)
                .await?
            {
                careers.entry(career).or_default().push(assist);
            }
        }
    } else if let Ok(hero_id) = ext_trimmed.parse::<i32>() {
        for (candidate_id, is_friend) in candidates {
            let Some((career, assist)) = ProfileManager::new(candidate_id)
                .assist_hero(db, hero_id, is_friend)
                .await?
            else {
                continue;
            };
            careers.entry(career).or_default().push(assist);
        }
    } else {
        tracing::warn!(
            assist_type = request.assist_type,
            ext = request.ext,
            "assist roster selector is not implemented"
        );
    }

    Ok(RefreshAssistReply {
        assist_type: request.assist_type,
        assist_hero_careers: careers
            .into_iter()
            .map(|(career, assist_hero_infos)| AssistHeroCareerNo {
                career: Some(career),
                assist_hero_infos,
            })
            .collect(),
        ext: request.ext,
    })
}
