use crate::utils::{CommandResult, Context, Error};
use openai_api_rs::v1::api::Client;
use openai_api_rs::v1::chat_completion;
use openai_api_rs::v1::chat_completion::{ChatCompletionRequest, ChatCompletionResponse};
use poise::CreateReply;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Spanish,
    Japanese,
}

impl Language {
    fn name(self) -> &'static str {
        match self {
            Language::Spanish => "Spanish",
            Language::Japanese => "Japanese",
        }
    }

    pub fn opposite_of(text: &str) -> Language {
        if text.chars().any(is_japanese_char) {
            Language::Spanish
        } else {
            Language::Japanese
        }
    }
}

fn is_japanese_char(c: char) -> bool {
    matches!(c,
        '\u{3040}'..='\u{30FF}' // hiragana + katakana
        | '\u{4E00}'..='\u{9FFF}' // CJK kanji
        | '\u{FF66}'..='\u{FF9F}' // half-width katakana
    )
}

#[poise::command(
    prefix_command,
    slash_command,
    guild_only,
    category = "Info",
    aliases("tr"),
    guild_cooldown = 5,
)]
pub async fn translate(
    ctx: Context<'_>,
    #[description = "Texto a traducir (español ↔ japonés)"]
    #[rest]
    text: String,
) -> CommandResult {
    let loading = ctx.say("Cargando...").await?;
    let target = Language::opposite_of(&text);
    let message = translate_text(text, target).await?;
    let reply = CreateReply::default().content(message);

    loading.edit(ctx, reply).await?;

    Ok(())
}

fn create_request(text: String, target: Language) -> Result<ChatCompletionResponse, Error> {
    let url = dotenvy::var("OPENAI_API_BASE").expect("OPENAI_API_BASE not found");
    let api_key = dotenvy::var("OPENAI_API_KEY").expect("OPENAI_API_KEY not found");
    let model = dotenvy::var("AI_MODEL").expect("AI_MODEL not found");
    let client = Client::new_with_endpoint(url, api_key);

    let prompt = format!(
        "Translate the following segment into {}, without additional explanation.\n\n{text}",
        target.name()
    );

    let req = ChatCompletionRequest::new(
        model,
        vec![chat_completion::ChatCompletionMessage {
            role: chat_completion::MessageRole::user,
            content: chat_completion::Content::Text(prompt),
            name: None,
        }],
    )
    .temperature(0.7)
    .top_p(0.6)
    .max_tokens(1024);

    Ok(client.chat_completion(req)?)
}

pub async fn translate_text(text: String, target: Language) -> Result<String, Error> {
    let response = tokio::task::spawn_blocking(move || create_request(text, target)).await??;

    response
        .choices
        .into_iter()
        .next()
        .and_then(|choice| choice.message.content)
        .map(|message| message.trim().to_string())
        .ok_or_else(|| Error::from("No se recibió una respuesta válida del modelo de traducción".to_string()))
}