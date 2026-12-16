# The app has a message of this id too, which says something else.
files = { $count ->
    [one] One file
   *[other] { NUMBER($count, maximumFractionDigits: 1) } files
}
