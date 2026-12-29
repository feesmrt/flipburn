// Chapter 5: Scanner.
//
// The scanner sees the planets and moons, but nobody
// reads its data. Save: Cmd+S (Ctrl+S).
//
// A list is many things of the same kind, one after
// another, like a shopping list. The list
// objects has two values in every entry:
//     name       the name, for example "Moon"
//     distance   the distance in millions of kilometers
// You take out a value with the dot: object.name
//
// [Object] means: a list of objects. The & in front
// means: you may look at it. Keep both as they are.

use crate::*;

// 1. How many objects are in the list?
//    count is that number.
//    usize is a whole number from 0, without a point.
pub fn count(objects: &[Object]) -> usize {
    0
}

// 2. How many are closer than 1.0 million kilometers?
//    nearby means close to the ship.
//    for goes through a list, one entry after the
//    other. let mut creates a value that is allowed
//    to change. This is how you add up prices:
//        let mut total = 0.0;
//        for price in prices {
//            total += price;
//        }
pub fn nearby(objects: &[Object]) -> usize {
    0
}

// 3. Which object is the closest? (nearest)
//    An empty list has none. For that, Rust has
//    Option, a kind of box: Some(object) is one with
//    something inside, None is the empty one.
pub fn nearest(objects: &[Object]) -> Option<&Object> {
    None
}
