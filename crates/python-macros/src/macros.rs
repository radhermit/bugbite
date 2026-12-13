/// Returns early from a function with a [`syn::Error`] spanned to the given tokens.
///
/// Accepts either a single message expression or a format string with arguments.
///
/// # Examples
///
/// ```ignore
/// bail!(&item, "expected a tuple struct");
/// bail!(&ident, "unsupported attribute `{}`", ident);
/// ```
macro_rules! bail {
    ($span:expr, $msg:expr $(,)?) => {
        return Err(syn::Error::new_spanned($span, $msg))
    };
    ($span:expr, $fmt:expr, $($arg:tt)+) => {
        return Err(syn::Error::new_spanned($span, format!($fmt, $($arg)+)))
    };
}
pub(crate) use bail;
