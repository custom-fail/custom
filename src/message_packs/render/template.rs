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

/// Checks does render return a message-template's falsey value, other returned value is treated as true.
/// Renders that finish with templates result in this function returning error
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
        ExecutionResult::Value(Value::Integer(value)) => Ok(value != 0),
        ExecutionResult::Value(Value::Float(value)) => Ok(value != 0.0),
        ExecutionResult::Value(_) => Ok(true),
        ExecutionResult::Template(output) => bool::from_str(output.trim())
            .map_err(|err| RenderError(RenderErrorKind::BoolConversion(err))),
    }
}
