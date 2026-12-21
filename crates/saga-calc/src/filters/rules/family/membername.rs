//! The family rules that apply a person rule on names to the father, the mother or the children: `FatherHasNameOf`, `RegExpChildName` and the others of gramps/gen/filters/rules/family/.
//!
//! Not a Gramps file: Gramps writes each of these nine rules as a subclass of `HasNameOf`, `RegExpName` or `SearchName` whose `apply_to_one` calls the parent's on the member; here they share [`MemberRule`].

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::ApplyPerson;
use crate::filters::rules::{Rule, RuleBase, RuleClass};

/// The members of the family a rule looks at.
#[derive(Debug, Clone, Copy)]
pub enum Member {
    /// `family.father_handle`.
    Father,
    /// `family.mother_handle`.
    Mother,
    /// `family.child_ref_list`: a match of any child.
    Child,
}

/// A family rule that matches when the person rule `apply` matches its member.
#[derive(Debug)]
pub struct MemberRule {
    base: RuleBase,
    member: Member,
    apply: ApplyPerson,
}

/// The constructor of a family rule on a member.
pub(crate) fn make_member_rule(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
    member: Member,
    apply: ApplyPerson,
) -> Arc<dyn Rule> {
    Arc::new(MemberRule {
        base: RuleBase::new(class, arg, use_regex, use_case),
        member,
        apply,
    })
}

impl Rule for MemberRule {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let parent = |handle: &Option<String>| -> Result<bool, Error> {
            match handle.as_deref().filter(|h| !h.is_empty()) {
                Some(handle) => {
                    let person: Person = db.get_person_from_handle(handle)?;
                    (self.apply)(&self.base, db, &person)
                }
                None => Ok(false),
            }
        };
        match (self.member, obj) {
            (Member::Father, Obj::Family(family)) => parent(&family.father_handle),
            (Member::Mother, Obj::Family(family)) => parent(&family.mother_handle),
            (Member::Child, Obj::Family(family)) => {
                for child_ref in &family.child_ref_list {
                    let child =
                        db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or_default())?;
                    if (self.apply)(&self.base, db, &child)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Member::Father, _) => Err(obj.no_attribute("father_handle")),
            (Member::Mother, _) => Err(obj.no_attribute("mother_handle")),
            (Member::Child, _) => Err(obj.no_attribute("child_ref_list")),
        }
    }
}
