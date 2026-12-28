pub mod avatars;
pub mod config;
pub mod constants;
#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions"
))]
pub mod duration;
pub mod embeds;
pub mod errors;
pub mod macros;
pub mod messages;
pub mod modals;
pub mod uppercase;

#[macro_export]
macro_rules! all_macro {
  ($attr: meta; $($v:vis mod $__: ident;)*) => {
    $(
        #[$attr]
        $v mod $__;
    )*
  };
  ($attr: meta; $(use $__: path;)*) => {
    $(
        #[$attr]
        use $__;
    )*
  }
}

#[macro_export]
macro_rules! env_unwrap {
    ($name: expr) => {
        std::env::var($name).unwrap_or_else(|_| panic!("There is no {} environment viable", $name))
    };
}
