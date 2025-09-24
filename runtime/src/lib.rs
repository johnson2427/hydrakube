pub use pallet_kubeconfig_access;

// Add to construct_runtime!
construct_runtime!(
    pub enum Runtime where
        Block = Block,
        NodeBlock = opaque::Block,
        UncheckedExtrinsic = UncheckedExtrinsic
    {
        KubeconfigAccess: pallet_kubeconfig_access::{Pallet, Call, Storage, Event<T>},
    }
);

impl pallet_kubeconfig_access::Config for Runtime {
    type RuntimeEvent = RuntimeEvent;
    type BlockNumber = BlockNumber;
}
