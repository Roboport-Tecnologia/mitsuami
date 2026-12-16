files = { $count ->
    [one] Um arquivo
   *[other] { NUMBER($count, maximumFractionDigits: 1) } arquivos
}
