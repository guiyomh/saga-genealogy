---
name: check-person
description: Check what a family tree kept in Saga says of a person against the records it holds - birth, parents, marriages, death - and grade each fact as proven, probable, to verify or contradicted. Use when the user asks what is proven, what is wrong, or whether a person's sheet can be trusted.
---

# Check a person

Use the tools of the Saga server. Check what the user asked about; without more, the birth, the parents, the marriages and the death.

1. Find the person with `search_people`, then read them with `get_person`. If several people fit, say what tells them apart and ask which one.
2. Read each event with `get_event`, each family with `get_family`, and each citation that supports them with `get_citation`. Note what has no source, and what is only mentioned.
3. Open the images of the records with `get_media`, asking for the image: the whole image, then the part where the record is framed, then its margin. A transcription kept in the tree tells where to look; it does not replace the image. If an image is missing or cannot be read, say so.
4. Compare the tree with each record, field by field: date, place, names, age, parents, and the notes in the margin. Look for what the record says and the tree does not have, too.
5. Check that the dates can go together: a birth after a mother's death, a parent under 14, a child born more than a year after a father's death. Such a sign asks for a second look at the records; it proves nothing alone.
6. Grade each fact.

## The answer

- Start with what the tree says otherwise than its record, then where two sources disagree, with what each says. Then the birth, the parents one by one, the marriages and the death.
- For each fact: the grade, what it rests on in a few words, and the IDs.
- End with one record to look for next, and what it would settle.
- Leave out what you checked and found right when the user only asked for the errors.
