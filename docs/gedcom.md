# The words of Saga in a GEDCOM file

A GEDCOM file that Saga writes puts everything where the standard, 5.5.1 or 7.0, has a place for it. What the standard has no place for is in words of Saga's own, which start with `_` as the standard allows. Saga reads them back; another program may ignore them or keep them as they are. In a 7.0 file, the header declares each word that the file uses, with the address of its paragraph here.

Below a word of Saga, the words of the standard keep their meaning: `TYPE`, `DATE`, `SOUR`, `NOTE` or `SNOTE`, `OBJE`. The types are in English. An example is given with the level of its first line written 1.

## _ATTR

An attribute of the line above it: an event, a citation, a source, an image or a link to an image; or an attribute of a person that has a type and no value. `TYPE` says which. It may have notes, sources, `_PRIV` and `_LINK`.

```
1 _ATTR 3rd floor
2 TYPE Room
```

## _CROP

The part of an image that is about someone or something: the left, top, right and bottom sides, in percent of the size of the image. 7.0 has `CROP`, in pixels: Saga uses it when it knows the size of the image.

## _DATE

The date of a name or of an image. Under a `DATE` of 7.0, the date as 5.5.1 writes it, when 7.0 has no word for it (`PHRASE` has it as a text).

## _DEG

A degree, as an event of a person.

## _ELEC

An election, as an event of a person.

## _EMAIL

An e-mail address of a person, in 7.0, which has one only under an event or an address.

## _FACT

`Y` says that the event above is an attribute of the person or the family, as `OCCU`, for which the standard has one word for both.

## _FAX

A fax number of a person, in 7.0.

## _FREL

What the child is for the father, or the first parent, when the standard has no word for it or when it is not the same for both parents. The values are those of `PEDI`, `stepchild`, `sponsored`, `none`, `unknown` or a free text.

## _FSFTID

The number of a person in the tree of FamilySearch.

## _LINK

`Y` says that the attribute is about the link between the event and the person or the citation above, and not about the event or the citation themselves.

## _MDCL

A medical information, as an event of a person.

## _MEDI

The medium of a source in an archive, when the standard has no word for it.

## _MILT

A military service, as an event of a person.

## _MREL

What the child is for the mother, or the second parent: see [_FREL](#_frel).

## _NONE

`Y` says that the value above is there only because the standard wants one: the name of an owner without a name, the type of an event or an attribute that has none.

## _NOTE

A note, where the standard has no place for one.

## _PHON

A telephone number of a person, in 7.0.

## _PRIV

`Y` says that what is above is private.

## _REL

The type of a union: `Married`, `Unmarried`, `Civil Union`, `Unknown` or a free text.

## _RUFNAME

The name that the person goes by, among the given names.

## _SOUR

A citation, where the standard has no place for one.

## _STATUS

The status of an ordinance of the Latter-day Saints, without the day that the standard wants with it.

## _TITL

The description of a telephone number, an e-mail address or a site.

## _TYPE

The type of a note, of the text of a source or of an image: `Transcript`, `Translation`, `Source text`…

## _URL

The address of a site about a person, in 7.0, with its title (`TITL`) and its type (`TYPE`).

## _WWW

A site of a person, in 7.0.

## _APID

The number of a record at Ancestry, under the citation or the source.

## _XREF

The number that the record has in Saga, when 7.0 does not allow it: it wants capital letters, figures and `_` only.
