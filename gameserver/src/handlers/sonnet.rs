use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
};
use logic::sonnet::SonnetManager;
use prost::Message;
use sonettobuf::{
    CmdId, SonnetConsumeWordRequest, SonnetGetInfoRequest, SonnetUseWordRequest, SonnetWordPush,
};

pub async fn on_sonnet_get_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let _ = SonnetGetInfoRequest::decode(&req.data[..])?;
    let reply = SonnetManager::new(player_id).get_info(ctx.state.db).await?;
    ctx.send_reply(CmdId::SonnetGetInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_sonnet_use_word(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = SonnetUseWordRequest::decode(&req.data[..])?;
    let word_id = msg.id.ok_or(AppError::InvalidRequest)?;
    let (reply, pushed_words) = SonnetManager::new(player_id)
        .use_word(ctx.state.db, word_id)
        .await?;
    if !pushed_words.is_empty() {
        ctx.notify(
            CmdId::SonnetWordPushCmd,
            SonnetWordPush {
                words: pushed_words,
            },
        )
        .await?;
    }
    ctx.send_reply(CmdId::SonnetUseWordCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_sonnet_consume_word(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let _ = SonnetConsumeWordRequest::decode(&req.data[..])?;
    let (reply, pushed_words) = SonnetManager::new(player_id)
        .consume_words(ctx.state.db)
        .await?;
    if !pushed_words.is_empty() {
        ctx.notify(
            CmdId::SonnetWordPushCmd,
            SonnetWordPush {
                words: pushed_words,
            },
        )
        .await?;
    }
    ctx.send_reply(CmdId::SonnetConsumeWordCmd, reply, 0, req.up_tag)
        .await
}
