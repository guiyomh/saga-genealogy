// On a narrow screen the pages of the guide are in a row that scrolls: show the one being read.
{
  const pages = document.querySelector(".cotes");
  const current = pages.querySelector("[aria-current]");
  pages.scrollLeft = current.offsetLeft - pages.offsetLeft - 18;
}
