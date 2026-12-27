use std::convert::Infallible;
use std::fmt::{Debug, Display, Formatter};
use warp::Reply;
use warp::http::StatusCode;
use warp::reject::Reject;

#[derive(Debug)]
pub enum Rejection {
    #[cfg(feature = "http-interactions")]
    BodyNotConvertableToString,
    #[cfg(feature = "http-interactions")]
    InvalidSignature,
    #[cfg(feature = "api")]
    Unauthorized,
    #[cfg(feature = "api")]
    Forbidden,
    #[cfg(feature = "api")]
    NotMutualGuild,
    #[cfg(feature = "api")]
    NotFound(String),
    #[cfg(feature = "api")]
    BadRequest(String),
    Internal(anyhow::Error),
}

impl Display for Rejection {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(feature = "http-interactions")]
            Rejection::BodyNotConvertableToString => {
                f.write_str("Cannot convert bytes from body into utf8 encoded string")
            }
            #[cfg(feature = "http-interactions")]
            Rejection::InvalidSignature => f.write_str("Couldn't verify signature"),
            #[cfg(feature = "api")]
            Rejection::Unauthorized => f.write_str("Invalid authorization data provided"),
            #[cfg(feature = "api")]
            Rejection::Forbidden => f.write_str("You do not have permission to access this guild"),
            #[cfg(feature = "api")]
            Rejection::NotMutualGuild => {
                f.write_str("You can't manage this guild without adding bot first")
            }
            #[cfg(feature = "api")]
            Rejection::NotFound(msg) => f.write_str(msg),
            #[cfg(feature = "api")]
            Rejection::BadRequest(msg) => f.write_str(msg),
            Rejection::Internal(err) => std::fmt::Display::fmt(&err, f),
        }?;
        Ok(())
    }
}

// impl warp::reject::

#[macro_export]
macro_rules! err {
    ($err: expr) => {
        Err($crate::reject!($err))
    };
}

#[macro_export]
macro_rules! reject {
    ($err: expr) => {
        (warp::reject::custom($err))
    };
}

pub trait MapErrorIntoInternalRejection<T> {
    fn map_rejection(self) -> Result<T, warp::Rejection>;
}

impl<T, E: Into<anyhow::Error>> MapErrorIntoInternalRejection<T> for Result<T, E>
where
    Self: Sized,
{
    fn map_rejection(self) -> Result<T, warp::Rejection> {
        self.map_err(|err| reject!(Rejection::Internal(err.into())))
    }
}

impl Reject for Rejection {}

pub async fn handle_rejection(rejection: warp::Rejection) -> Result<impl Reply, Infallible> {
    Ok(if let Some(rejection) = rejection.find::<Rejection>() {
        warp::reply::with_status(
            rejection.to_string(),
            match rejection {
                #[cfg(feature = "http-interactions")]
                Rejection::BodyNotConvertableToString => StatusCode::BAD_REQUEST,
                #[cfg(feature = "http-interactions")]
                Rejection::InvalidSignature => StatusCode::BAD_REQUEST,
                #[cfg(feature = "api")]
                Rejection::Unauthorized => StatusCode::UNAUTHORIZED,
                #[cfg(feature = "api")]
                Rejection::Forbidden => StatusCode::FORBIDDEN,
                #[cfg(feature = "api")]
                Rejection::NotMutualGuild => StatusCode::FORBIDDEN,
                #[cfg(feature = "api")]
                Rejection::NotFound(_) => StatusCode::NOT_FOUND,
                #[cfg(feature = "api")]
                Rejection::BadRequest(_) => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            },
        )
    } else if rejection.is_not_found() {
        warp::reply::with_status("Not Found".to_string(), StatusCode::NOT_FOUND)
    } else if rejection.find::<warp::reject::InvalidQuery>().is_some() {
        warp::reply::with_status(
            "Invalid query parameters".to_string(),
            StatusCode::BAD_REQUEST,
        )
    } else if rejection
        .find::<warp::filters::body::BodyDeserializeError>()
        .is_some()
    {
        warp::reply::with_status("Invalid request body".to_string(), StatusCode::BAD_REQUEST)
    } else if rejection.find::<warp::reject::PayloadTooLarge>().is_some() {
        warp::reply::with_status(
            "Payload too large".to_string(),
            StatusCode::PAYLOAD_TOO_LARGE,
        )
    } else {
        warp::reply::with_status(
            "Internal Server Error".to_string(),
            StatusCode::INTERNAL_SERVER_ERROR,
        )
    })
}
