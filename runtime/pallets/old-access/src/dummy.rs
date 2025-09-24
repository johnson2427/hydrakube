#![cfg_attr(not(feature = "std"), no_std)]

use frame_support::{dispatch::DispatchResult, pallet_prelude::*};
use frame_system::pallet_prelude::*;
use scale_info::TypeInfo;

#[frame_support::pallet]
pub mod pallet {
    use super::*;

    pub type NodeId = u32;

    #[derive(Encode, Decode, Clone, PartialEq, Eq, RuntimeDebug, TypeInfo)]
    pub struct KubeconfigAccess<BlockNumber> {
        pub requested_at: BlockNumber,
        pub approved: bool,
    }

    #[pallet::pallet]
    #[pallet::without_storage_info]
    pub struct Pallet<T>(_);

    #[pallet::config]
    pub trait Config: frame_system::Config {
        type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;
    }

    #[pallet::storage]
    #[pallet::getter(fn requests)]
    pub type Requests<T: Config> = StorageDoubleMap<
        _,
        Blake2_128Concat,
        T::AccountId,
        Blake2_128Concat,
        NodeId,
        KubeconfigAccess<T::BlockNumber>,
    >;

    #[pallet::event]
    #[pallet::generate_deposit(pub(super) fn deposit_event)]
    pub enum Event<T: Config> {
        KubeconfigRequested {
            requester: T::AccountId,
            node_id: NodeId,
        },
        KubeconfigApproved {
            requester: T::AccountId,
            node_id: NodeId,
        },
    }

    #[pallet::error]
    pub enum Error<T> {
        AlreadyRequested,
        NoRequestFound,
    }

    #[pallet::call]
    impl<T: Config> Pallet<T> {
        #[pallet::weight(())]
        pub fn request_access(origin: OriginFor<T>, node_id: NodeId) -> DispatchResult {
            let who = ensure_signed(origin)?;

            ensure!(
                !Requests::<T>::contains_key(&who, &node_id),
                Error::<T>::AlreadyRequested
            );

            let now = <frame_system::Pallet<T>>::block_number();

            Requests::<T>::insert(
                &who,
                &node_id,
                KubeconfigAccess {
                    requested_at: now,
                    approved: false,
                },
            );

            Self::deposit_event(Event::KubeconfigRequested {
                requester: who,
                node_id,
            });

            Ok(())
        }

        #[pallet::weight(())]
        pub fn approve_access(
            origin: OriginFor<T>,
            requester: T::AccountId,
            node_id: NodeId,
        ) -> DispatchResult {
            let _who = ensure_signed(origin)?;

            Requests::<T>::try_mutate(&requester, &node_id, |maybe_access| {
                let access = maybe_access.as_mut().ok_or(Error::<T>::NoRequestFound)?;
                access.approved = true;
                Ok(())
            })?;

            Self::deposit_event(Event::KubeconfigApproved { requester, node_id });

            Ok(())
        }
    }
}
