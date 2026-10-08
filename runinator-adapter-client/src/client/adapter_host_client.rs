#[allow(unused_imports)]
use super::*;

pub trait AdapterHostClient:
    AdapterPoller + AdapterVerifier + AdapterValidator + AdapterHostAdmin
{
}

impl<T: AdapterPoller + AdapterVerifier + AdapterValidator + AdapterHostAdmin> AdapterHostClient
    for T
{
}
