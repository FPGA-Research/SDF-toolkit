#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ModelError(pub String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct NameError(pub String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct UnalignableDelayError(pub String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DelayArithmeticError {
    #[error(transparent)]
    PulseLimits(ModelError),
    #[error(transparent)]
    Unalignable(#[from] UnalignableDelayError),
}
