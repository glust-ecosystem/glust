pub type UserId = Int

pub type UserName = String

pub type UserTuple = #(UserId, UserName)

pub fn make_user(id: UserId, name: UserName) -> UserTuple {
  #(id, name)
}

pub fn get_id(user: UserTuple) -> UserId {
  user.0
}
