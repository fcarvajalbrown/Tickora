#[derive(Debug)]
pub enum Node<C: 'static, A: 'static> {
    First(&'static [Node<C, A>]),
    When(C, &'static Node<C, A>),
    Do(A),
}

impl<C: Copy, A: Copy> Node<C, A> {
    pub fn choose(&self, holds: &impl Fn(C) -> bool) -> Option<A> {
        match self {
            Node::First(children) => children.iter().find_map(|child| child.choose(holds)),
            Node::When(condition, child) if holds(*condition) => child.choose(holds),
            Node::When(..) => None,
            Node::Do(act) => Some(*act),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: Node<char, u8> = Node::First(&[
        Node::When('a', &Node::When('b', &Node::Do(1))),
        Node::When('b', &Node::First(&[Node::When('c', &Node::Do(2))])),
        Node::Do(3),
    ]);

    #[test]
    fn the_first_branch_whose_conditions_all_hold_is_chosen() {
        let chosen = |facts: &str| TREE.choose(&|fact| facts.contains(fact));
        assert_eq!(chosen("abc"), Some(1));
        assert_eq!(chosen("bc"), Some(2));
        assert_eq!(chosen("a"), Some(3));
        assert_eq!(chosen(""), Some(3));
    }

    #[test]
    fn a_tree_with_no_open_branch_chooses_nothing() {
        const SHUT: Node<char, u8> = Node::First(&[Node::When('a', &Node::Do(1))]);
        assert_eq!(SHUT.choose(&|_| false), None);
    }
}
