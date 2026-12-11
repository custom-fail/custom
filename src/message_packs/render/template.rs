use std::str::FromStr;

use message_template::{Context as TemplateContext, ExecutionResult, Value};

use super::{RenderError, RenderErrorKind};

pub(super) async fn render_option(
    target: &Option<String>,
    data: &TemplateContext<'_>,
) -> Result<Option<String>, RenderError> {
    let Some(template) = target.as_ref() else {
        return Ok(None);
    };

    render_text(template, data).await
}

pub(super) async fn render_text(
    content: &str,
    context: &TemplateContext<'_>,
) -> Result<Option<String>, RenderError> {
    if !content.contains("{{") {
        return Ok(Some(content.to_string()));
    }

    match message_template::run(content, Some(context))
        .await
        .map_err(|err| RenderError(RenderErrorKind::Template(err)))?
    {
        ExecutionResult::Template(output) => Ok(Some(output)),
        ExecutionResult::Value(Value::Null) => Ok(None),
        ExecutionResult::Value(value) => Ok(Some(value.to_string())),
    }
}

pub(super) async fn render_bool(
    content: &str,
    context: &TemplateContext<'_>,
) -> Result<bool, RenderError> {
    match message_template::run(content, Some(context))
        .await
        .map_err(|err| RenderError(RenderErrorKind::Template(err)))?
    {
        ExecutionResult::Value(Value::Bool(value)) => Ok(value),
        ExecutionResult::Value(Value::Null) => Ok(false),
        ExecutionResult::Value(value) => {
            let text = value.to_string();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(false)
            } else {
                bool::from_str(trimmed)
                    .map_err(|err| RenderError(RenderErrorKind::BoolConversion(err)))
            }
        }
        ExecutionResult::Template(output) => {
            let trimmed = output.trim();
            if trimmed.is_empty() {
                Ok(false)
            } else {
                bool::from_str(trimmed)
                    .map_err(|err| RenderError(RenderErrorKind::BoolConversion(err)))
            }
        }
    }
}
